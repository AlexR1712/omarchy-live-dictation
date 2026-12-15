use crate::{
    service::{Service, Snapshot},
    *,
};
use std::{
    fs::{self, DirBuilder, File},
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    signal::unix::{SignalKind, signal},
    sync::{Semaphore, broadcast, mpsc, oneshot, watch},
    time::timeout,
};

pub fn directory() -> Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("XDG_RUNTIME_DIR").context("Missing XDG_RUNTIME_DIR")?)
            .join("live-dictation"),
    )
}

struct Response {
    snapshot: Snapshot,
    changes: broadcast::Receiver<Snapshot>,
    levels: watch::Receiver<Snapshot>,
}
type Query = (Request, oneshot::Sender<Result<Response>>);

async fn send(socket: &mut UnixStream, snapshot: &Snapshot) -> Result<()> {
    let mut bytes = serde_json::to_vec(snapshot)?;
    bytes.push(b'\n');
    timeout(Duration::from_secs(2), socket.write_all(&bytes)).await??;
    Ok(())
}

async fn connection(mut socket: UnixStream, tx: mpsc::Sender<Query>) -> Result<()> {
    let mut line = String::new();
    timeout(
        Duration::from_secs(2),
        BufReader::new((&mut socket).take(1024)).read_line(&mut line),
    )
    .await??;
    ensure!(line.ends_with('\n'), "Invalid request");
    let req: Request = serde_json::from_str(&line)?;
    let watch = req.action == Action::Watch;
    let include_text = req.include_text && matches!(req.action, Action::Watch | Action::Status);
    let (reply, response) = oneshot::channel();
    tx.send((req, reply))
        .await
        .map_err(|_| anyhow::anyhow!("Service closed"))?;
    let Response {
        snapshot,
        mut changes,
        mut levels,
    } = match response.await? {
        Ok(r) => r,
        Err(error) => {
            let msg = serde_json::json!({"rejected":error.to_string()});
            socket.write_all(format!("{msg}\n").as_bytes()).await?;
            return Ok(());
        }
    };
    send(&mut socket, &snapshot).await?;
    if !watch {
        return Ok(());
    }
    let mut seq = snapshot.seq;
    loop {
        let mut next = tokio::select! {
            biased;
            _=socket.read_u8()=>break,
            change=changes.recv()=>change?,
            result=levels.changed()=>{
                result?;
                levels.borrow_and_update().clone()
            }
        };
        if next.seq > seq {
            if !include_text {
                next.text.clear();
            }
            send(&mut socket, &next).await?;
            seq = next.seq;
        }
    }
    Ok(())
}

pub async fn serve(default: Language) -> Result<()> {
    let dir = directory()?;
    DirBuilder::new().mode(0o700).recursive(true).create(&dir)?;
    let meta = fs::symlink_metadata(&dir)?;
    ensure!(
        meta.is_dir()
            && meta.mode() & 0o077 == 0
            && meta.uid() == fs::metadata(dir.parent().unwrap())?.uid(),
        "Expected a private live-dictation directory under XDG_RUNTIME_DIR"
    );
    let lock = File::create(dir.join("lock"))?;
    lock.try_lock().context("Service already running")?;
    let path = dir.join("control.sock");
    if path.exists() {
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    let (tx, mut rx) = mpsc::channel::<Query>(32);
    let clients = Arc::new(Semaphore::new(32));
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut service = Service::new(default);
    audio::warm_up(default);
    let mut check = tokio::time::interval(Duration::from_millis(500));
    check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _=check.tick(), if service.monitoring()=> service.check_privacy().await,
            _=term.recv()=>break,
            _=interrupt.recv()=>break,
            accepted=listener.accept()=>{
                let (stream,_)=accepted?;
                let Ok(permit)=clients.clone().try_acquire_owned() else {continue;};
                let tx=tx.clone();
                tokio::spawn(async move {
                    let _permit=permit;
                    let _=connection(stream,tx).await;
                });
            }
            Some((req,reply))=rx.recv()=>{
                let action=req.action;
                let include_text=req.include_text && matches!(action, Action::Watch | Action::Status);
                let previous=service.session();
                let result=service.command(req).await.map(|()|Response{
                    snapshot:service.response(action,include_text),
                    changes:service.changes.subscribe(),
                    levels:service.levels.subscribe(),
                });
                // Give a newly opened surface one interval to map. Status
                // requests and audio frames must not postpone the next check.
                if result.as_ref().is_ok_and(|r| r.snapshot.session != previous) {
                    check.reset();
                }
                let _=reply.send(result);
            }
            ()=service.next()=>{}
        }
    }
    fs::remove_file(path)?;
    Ok(())
}

pub async fn client(req: Request) -> Result<()> {
    let mut socket = UnixStream::connect(directory()?.join("control.sock"))
        .await
        .context("Start the service with systemctl --user start live-dictation")?;
    socket.write_all(&serde_json::to_vec(&req)?).await?;
    socket.write_all(b"\n").await?;
    let mut lines = BufReader::new(socket).lines();
    let first = timeout(Duration::from_secs(6), lines.next_line())
        .await??
        .context("Service closed")?;
    if let Some(error) = serde_json::from_str::<serde_json::Value>(&first)?["rejected"].as_str() {
        bail!("{error}");
    }
    if matches!(req.action, Action::Watch | Action::Status) {
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        writeln!(out, "{first}")?;
        while let Some(line) = lines.next_line().await? {
            writeln!(out, "{line}")?;
        }
    }
    Ok(())
}

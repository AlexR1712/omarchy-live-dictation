use crate::{
    engine::{Document, Engine, Models, Update},
    *,
};
use std::{
    process::Stdio,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::{
    io::AsyncReadExt,
    process::Command,
    sync::{mpsc, oneshot},
    time::timeout,
};

// Sessions borrow models while decoding. Serializing access also bounds
// memory during a burst of cancel/restart requests.
static MODELS: Mutex<Option<(Models, bool)>> = Mutex::new(None);

pub enum Event {
    Listening(tokio::time::Instant),
    Level(f32, u64),
    Partial(Update),
    Finished(Result<Update>),
    Delivered(Result<()>),
}

// An explicit End distinguishes stop from producer failure or cancellation.
enum Input {
    Samples(Vec<i16>),
    End,
}

// A logarithmic meter keeps quieter voices readable. Remove any DC offset.
fn meter(pcm: &[i16]) -> f32 {
    let count = pcm.len() as f32;
    let mean = pcm.iter().map(|&x| x as f32).sum::<f32>() / count;
    let power = pcm.iter().map(|&x| (x as f32 - mean).powi(2)).sum::<f32>() / count;
    let db = 10. * (power.max(1.) / 32768_f32.powi(2)).log10();
    ((db + 50.) / 38.).clamp(0., 1.)
}

fn samples(bytes: &[u8]) -> Vec<i16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&s| i16::from_le_bytes(s))
        .collect()
}

pub async fn run(
    language: Language,
    initial: String,
    file: Option<PathBuf>,
    mut stop: oneshot::Receiver<()>,
    events: mpsc::Sender<Event>,
) -> Result<Update> {
    let live = file.is_none();
    let mut source = if let Some(path) = file {
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-protocol_whitelist",
            "pipe",
            "-i",
            "pipe:0",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "s16le",
            "-",
        ])
        .stdin(std::fs::File::open(path).context("Cannot read audio file")?);
        cmd
    } else {
        let mut cmd = Command::new("pw-record");
        cmd.args([
            "--raw",
            "--rate=16000",
            "--channels=1",
            "--format=s16",
            "--latency=40ms",
            "-",
        ])
        .stdin(Stdio::null());
        cmd
    };
    let (tx, mut rx) = mpsc::channel(200);
    let updates = events.clone();
    let (ready, loaded) = oneshot::channel();
    let mut worker = tokio::task::spawn_blocking(move || {
        let lang = language.code();
        let mut cache = MODELS.lock().unwrap_or_else(|e| e.into_inner());
        ensure!(!updates.is_closed(), "Session cancelled");
        let auto = language == Language::Auto;
        if cache.as_ref().is_none_or(|(_, has_lid)| auto && !has_lid) {
            *cache = Some((Models::load(&models()?, lang)?, auto));
        }
        let mut engine = Engine::new(&cache.as_ref().unwrap().0, lang, &initial)?;
        ensure!(ready.send(()).is_ok(), "Session cancelled");
        while let Some(input) = rx.blocking_recv() {
            ensure!(!updates.is_closed(), "Session cancelled");
            match input {
                Input::End => return engine.finish(),
                Input::Samples(pcm) => {
                    if let Some(update) = engine.push(&pcm)? {
                        updates
                            .blocking_send(Event::Partial(update))
                            .context("Session ended")?;
                    }
                }
            }
        }
        bail!("Session cancelled")
    });
    if loaded.await.is_err() {
        return worker.await?;
    }
    ensure!(
        stop.try_recv().is_err(),
        "Stopped before the microphone was ready"
    );
    let started = tokio::time::Instant::now();
    let mut child = source
        .kill_on_drop(true)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context(if live {
            "Cannot start pw-record"
        } else {
            "Cannot start ffmpeg"
        })?;
    let mut stdout = child.stdout.take().unwrap();
    // Reap the child even when cancellation aborts this task or the decoder
    // fails. kill_on_drop alone can leave a zombie until the next recording.
    let (kill, killed) = oneshot::channel::<()>();
    let reaper = tokio::spawn(async move {
        tokio::select! {
            status = child.wait() => status,
            _ = killed => {
                child.start_kill()?;
                child.wait().await
            }
        }
    });
    let mut buf = [0u8; 1280];
    let mut held = 0;
    let mut listening = false;
    let mut last = None;
    loop {
        let n = tokio::select! {
            biased;
            _ = &mut stop => {
                drop(kill);
                reaper.await??;
                break;
            }
            result = &mut worker => return result?,
            read = timeout(Duration::from_secs(5), stdout.read(&mut buf[held..])) =>
                read.context("No audio received for 5 seconds")??,
        };
        if n == 0 {
            ensure!(
                !live,
                "Microphone disconnected. Check PipeWire and the default input."
            );
            ensure!(
                reaper.await??.success() && held % 2 == 0,
                "Cannot decode audio"
            );
            if held > 0 {
                let _ = tx.send(Input::Samples(samples(&buf[..held]))).await;
            }
            break;
        }
        let len = n + held;
        // FFmpeg pipe boundaries vary with scheduling. Feed file inference
        // consistent 40 ms blocks so phrase boundaries are reproducible.
        if !live && len < buf.len() {
            held = len;
            continue;
        }
        let pcm = samples(&buf[..len]);
        held = len % 2;
        if held > 0 {
            buf[0] = buf[len - 1];
        }
        if pcm.is_empty() {
            continue;
        }
        if !live {
            if tx.send(Input::Samples(pcm)).await.is_err() {
                return worker.await?;
            }
            continue;
        }

        if !listening {
            listening = true;
            events.send(Event::Listening(started)).await?;
        }
        if last.is_none_or(|t: Instant| t.elapsed() >= Duration::from_millis(34)) {
            let level = meter(&pcm);
            let _ = events.try_send(Event::Level(level, millis()));
            last = Some(Instant::now());
        }
        match tx.try_send(Input::Samples(pcm)) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(_)) => {
                bail!("Recognition cannot keep up with the microphone")
            }
            Err(_) => return worker.await?,
        }
    }
    let _ = tx.send(Input::End).await;
    worker.await?
}

pub fn warm_up(language: Language) {
    tokio::task::spawn_blocking(move || {
        let mut cache = MODELS.lock().unwrap_or_else(|e| e.into_inner());
        if cache.is_none()
            && let Ok(path) = models()
            && let Ok(model) = Models::load(&path, language.code())
        {
            *cache = Some((model, language == Language::Auto));
        }
    });
}

pub async fn transcribe(path: PathBuf, language: Language, json: bool) -> Result<()> {
    let (_stop, rx) = oneshot::channel();
    let (tx, mut updates) = mpsc::channel(16);
    let start = Instant::now();
    let mut task = tokio::spawn(run(language, String::new(), Some(path), rx, tx));
    let mut document = Document::default();
    let mut print = |u: Update, done: bool| -> Result<()> {
        document.apply(&u);
        let text = document.text();
        ensure!(!done || !text.trim().is_empty(), "No speech detected");
        if json {
            println!(
                "{}",
                serde_json::json!({"language":u.language,"confirmed":u.confirmed,
                "final":done,"text":text,"elapsed_ms":start.elapsed().as_millis()})
            );
        } else if done {
            println!("{text}");
        }
        Ok(())
    };
    loop {
        tokio::select! {
            biased;
            Some(Event::Partial(u))=updates.recv()=>print(u,false)?,
            result=&mut task=>{
                return print(result??,true);
            }
        }
    }
}

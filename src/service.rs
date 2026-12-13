use crate::{audio::Event, engine::Update, *};
use std::{fs, time::Duration};
use tokio::{
    sync::{broadcast, mpsc, oneshot, watch},
    task::JoinHandle,
    time::{Instant, timeout},
};

#[derive(Clone, Copy, Serialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
enum State {
    #[default]
    Idle,
    Starting,
    Listening,
    Finalizing,
    Completed,
    Cancelled,
    Error,
}

#[derive(Clone, Serialize, Default)]
pub struct Snapshot {
    v: u8,
    pub session: u64,
    pub seq: u64,
    event: &'static str,
    state: State,
    text: String,
    language: String,
    mode: &'static str,
    confirmed: bool,
    level: f32,
    capture_ms: u64,
    error: String,
    can_paste: bool,
    auto_paste: bool,
    #[serde(rename = "final")]
    is_final: bool,
}

impl Snapshot {
    fn update(&mut self, u: Update) {
        self.text = u.text;
        self.language = u.language;
        self.confirmed = u.confirmed;
    }
}

struct Recording {
    handle: JoinHandle<()>,
    stop: Option<oneshot::Sender<()>>,
    updates: mpsc::Receiver<Event>,
}
impl Drop for Recording {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

pub struct Service {
    default: Language,
    auto: bool,
    last: String,
    target: Option<delivery::Window>,
    job: Option<Recording>,
    pub snapshot: Snapshot,
    pub changes: broadcast::Sender<Snapshot>,
    pub levels: watch::Sender<Snapshot>,
    deadline: Option<Instant>,
}

fn language_path() -> Result<PathBuf> {
    Ok(home("XDG_STATE_HOME", ".local/state")?.join("live-dictation/language"))
}

impl Service {
    pub fn new(default: Language) -> Self {
        let last = language_path()
            .ok()
            .and_then(|p| fs::read_to_string(p).ok())
            .filter(|s| matches!(s.as_str(), "en" | "es" | "it" | "pt"))
            .unwrap_or_default();
        let snapshot = Snapshot {
            v: 1,
            session: millis(),
            mode: default.code(),
            language: default.code().into(),
            event: "snapshot",
            ..Default::default()
        };
        Self {
            default,
            auto: true,
            last,
            target: None,
            job: None,
            changes: broadcast::channel(64).0,
            levels: watch::channel(snapshot.clone()).0,
            snapshot,
            deadline: None,
        }
    }

    fn publish(&mut self, event: &'static str) {
        self.snapshot.seq += 1;
        self.snapshot.event = event;
        // Clear the retained meter frame as well when the transcript is discarded.
        self.levels.send_replace(self.snapshot.clone());
        if event != "audio_level" {
            let _ = self.changes.send(self.snapshot.clone());
        }
    }

    fn reset(&mut self, state: State) {
        self.job = None;
        self.target = None;
        self.deadline = None;
        self.snapshot = Snapshot {
            state,
            v: 1,
            session: self.snapshot.session,
            mode: self.default.code(),
            language: self.default.code().into(),
            seq: self.snapshot.seq,
            ..Default::default()
        };
    }

    fn fail(&mut self, message: String) {
        self.reset(State::Error);
        self.snapshot.error = message;
        self.publish("error");
    }

    fn finalizing(&mut self) {
        self.snapshot.state = State::Finalizing;
        self.snapshot.level = 0.;
        self.deadline = Some(Instant::now() + Duration::from_secs(30));
        self.publish("state");
    }

    async fn begin(&mut self, language: Language, auto_paste: bool) {
        self.reset(State::Starting);
        self.snapshot.session = (self.snapshot.session + 1).max(millis());
        self.auto = language == Language::Auto;
        self.snapshot.auto_paste = auto_paste;
        self.snapshot.mode = language.code();
        self.snapshot.language = language.code().into();
        self.snapshot.confirmed = !self.auto;
        self.publish("state");
        self.target = delivery::focused().await;
        let initial = self.last.clone();
        let (stop, rx) = oneshot::channel();
        let (tx, updates) = mpsc::channel(16);
        let handle = tokio::spawn(async move {
            let result = audio::run(language, initial, None, rx, tx.clone()).await;
            let _ = tx.send(Event::Finished(result)).await;
        });
        self.job = Some(Recording {
            handle,
            stop: Some(stop),
            updates,
        });
        self.deadline = Some(Instant::now() + Duration::from_secs(125));
    }

    fn review(&mut self) {
        self.job = None;
        self.snapshot.state = State::Completed;
        self.snapshot.is_final = true;
        self.snapshot.level = 0.;
        self.snapshot.can_paste = self.target.is_some();
        self.deadline = Some(Instant::now() + Duration::from_secs(300));
        self.publish("completed");
    }

    fn paste_or_review(&mut self) {
        let Some(window) = self.target.clone().filter(|_| self.snapshot.auto_paste) else {
            return self.review();
        };
        // Keep delivery inside the cancellable job. A new socket connection
        // must never restart delivery or discard a clipboard error.
        let (tx, updates) = mpsc::channel(1);
        let text = self.snapshot.text.clone();
        let handle = tokio::spawn(async move {
            let result = timeout(
                Duration::from_secs(3),
                delivery::deliver(&text, true, Some(&window)),
            )
            .await
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Clipboard timed out")));
            let _ = tx.send(Event::Delivered(result)).await;
        });
        self.job = Some(Recording {
            handle,
            stop: None,
            updates,
        });
        self.deadline = Some(Instant::now() + Duration::from_secs(5));
    }

    pub async fn command(&mut self, request: Request) -> Result<()> {
        use Action::*;
        use State::*;
        ensure!(
            request.session.is_none_or(|s| s == self.snapshot.session),
            "Stale session"
        );
        match request.action {
            Watch | Status => {}
            Toggle | Start if self.job.is_none() => {
                self.begin(request.language.unwrap_or(self.default), request.auto_paste)
                    .await
            }
            Start => bail!("Dictation is busy"),
            Stop | Toggle => {
                let Some(job) = &mut self.job else {
                    return Ok(());
                };
                if let Some(stop) = job.stop.take() {
                    let _ = stop.send(());
                    self.finalizing();
                } else if request.action == Toggle {
                    bail!("Dictation is finalizing");
                }
            }
            Cancel | Dismiss => {
                ensure!(
                    request.action == Cancel || self.job.is_none(),
                    "Cancel the recording first"
                );
                if self.job.is_some() {
                    self.reset(Cancelled);
                    self.publish("state");
                }
                self.reset(Idle);
                self.publish("state");
            }
            Copy | Paste => {
                ensure!(
                    self.snapshot.state == Completed && !self.snapshot.text.is_empty(),
                    "No completed transcript"
                );
                let result = timeout(
                    Duration::from_secs(3),
                    delivery::deliver(
                        &self.snapshot.text,
                        request.action == Paste,
                        self.target.as_ref(),
                    ),
                )
                .await
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Clipboard timed out")));
                if let Err(error) = result {
                    self.snapshot.error = error.to_string();
                    self.publish("error");
                    return Err(error);
                }
                self.reset(Idle);
                self.publish("state");
            }
        }
        Ok(())
    }

    // Each recording has a private channel. Dropping it discards all obsolete
    // results, even if the worker is still finishing its last inference call.
    pub async fn next(&mut self) {
        use State::*;
        let Some(deadline) = self.deadline else {
            return std::future::pending().await;
        };
        if self.job.is_none() {
            tokio::time::sleep_until(deadline).await;
            self.reset(Idle);
            self.publish("state");
            return;
        }
        let event =
            tokio::time::timeout_at(deadline, self.job.as_mut().unwrap().updates.recv()).await;
        match event {
            Err(_) => self.fail("Dictation timed out".into()),
            Ok(None) => self.fail("Recognition worker disconnected".into()),
            Ok(Some(Event::Delivered(Ok(())))) => {
                self.reset(Idle);
                self.publish("state");
            }
            Ok(Some(Event::Delivered(Err(error)))) => {
                self.snapshot.error = error.to_string();
                self.review();
            }
            Ok(Some(Event::Limit)) => {
                self.snapshot.auto_paste = false;
                self.job.as_mut().unwrap().stop.take();
                self.finalizing();
            }
            Ok(Some(Event::Listening)) if self.snapshot.state == Starting => {
                self.snapshot.state = Listening;
                self.publish("state");
            }
            Ok(Some(Event::Level(level, ms))) if self.snapshot.state == Listening => {
                self.snapshot.level = level;
                self.snapshot.capture_ms = ms;
                self.publish("audio_level");
            }
            Ok(Some(Event::Partial(u))) => {
                self.snapshot.update(u);
                self.publish("transcript");
            }
            Ok(Some(Event::Finished(Err(e)))) => self.fail(e.to_string()),
            Ok(Some(Event::Finished(Ok(u)))) => {
                if u.text.trim().is_empty() {
                    return self.fail("No speech detected".into());
                }
                if self.auto && u.confirmed {
                    self.last = u.language.clone();
                    if let Ok(path) = language_path()
                        && let Some(dir) = path.parent()
                    {
                        let _ = fs::create_dir_all(dir).and_then(|_| fs::write(path, &self.last));
                    }
                }
                self.snapshot.update(u);
                self.paste_or_review();
            }
            _ => {}
        }
    }
}

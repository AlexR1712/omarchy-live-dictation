use crate::{
    audio::Event,
    engine::{Document, Update},
    *,
};
use std::{fs, time::Duration};
use tokio::{
    sync::{broadcast, mpsc, oneshot, watch},
    task::JoinHandle,
    time::{Instant, timeout},
};

const CAPTURE_LIMIT: Duration = Duration::from_secs(120 * 60);

#[derive(Clone, Copy, Serialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
enum State {
    #[default]
    Idle,
    Consent,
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
    pub(super) text: String,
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
    fn update(&mut self, u: Update, document: &mut Document) {
        document.apply(&u);
        // Meter frames and the watcher backlog must stay small throughout the recording.
        const PREVIEW_BYTES: usize = 4096;
        let text = document.text();
        self.text = if text.len() <= PREVIEW_BYTES {
            text.to_owned()
        } else {
            let start = text.ceil_char_boundary(text.len() - PREVIEW_BYTES);
            format!("… {}", &text[start..])
        };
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
    guard: Option<privacy::Session>,
    pending: Option<Language>,
    private: bool,
    auto: bool,
    last: String,
    target: Option<delivery::Window>,
    desktop: delivery::Desktop,
    job: Option<Recording>,
    document: Document,
    snapshot: Snapshot,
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
            guard: None,
            pending: None,
            private: false,
            auto: true,
            last,
            target: None,
            desktop: Default::default(),
            job: None,
            changes: broadcast::channel(64).0,
            levels: watch::channel(snapshot.clone()).0,
            document: Document::default(),
            snapshot,
            deadline: None,
        }
    }

    pub fn response(&self, action: Action, include_text: bool) -> Snapshot {
        let mut snapshot = self.snapshot.clone();
        if !include_text {
            snapshot.text.clear();
        } else if action == Action::Status {
            snapshot.text = self.document.text().to_owned();
        }
        snapshot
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
        self.guard = None;
        self.pending = None;
        self.private = false;
        self.target = None;
        self.desktop = Default::default();
        self.document = Document::default();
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
        // A broken input after a long recording must not erase earlier speech
        // or automatically deliver a partial result.
        if !self.document.text().trim().is_empty() {
            self.snapshot.auto_paste = false;
            self.snapshot.error = format!("{message} Review the recovered text.");
            return self.review();
        }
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

    pub fn session(&self) -> u64 {
        self.snapshot.session
    }

    pub fn monitoring(&self) -> bool {
        self.guard.is_some() && (self.job.is_some() || self.pending.is_some() || self.private)
    }

    pub async fn check_privacy(&mut self) {
        if let Some(guard) = self.guard
            && guard
                .check_overlay(&self.desktop, Some(self.snapshot.session))
                .await
                .is_err()
        {
            self.reset(State::Idle);
            self.publish("state");
        }
    }

    async fn begin(
        &mut self,
        language: Language,
        auto_paste: bool,
        desktop: delivery::Desktop,
    ) -> Result<()> {
        let private = privacy::preference("private")?;
        let consent = !privacy::preference("microphone-allowed")?;
        let guard = privacy::Session::new()?;
        let target = delivery::focused(&desktop).await;
        let auto_paste = auto_paste
            && !private
            && !privacy::preference("review")?
            && !privacy::review_app(target.as_ref().and_then(|w| w.class.as_deref()))?;
        guard.check_overlay(&desktop, None).await?;
        self.reset(if consent {
            State::Consent
        } else {
            State::Starting
        });
        self.private = private;
        self.guard = Some(guard);
        self.target = target;
        self.snapshot.session = (self.snapshot.session + 1).max(millis());
        self.auto = language == Language::Auto;
        self.snapshot.auto_paste = auto_paste;
        self.snapshot.mode = language.code();
        self.snapshot.language = language.code().into();
        self.snapshot.confirmed = !self.auto;
        self.publish("state");
        self.desktop = desktop;
        if consent {
            self.pending = Some(language);
            self.deadline = Some(Instant::now() + Duration::from_secs(20));
        } else {
            self.record(language);
        }
        Ok(())
    }

    fn record(&mut self, language: Language) {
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
        self.deadline = Some(Instant::now() + Duration::from_secs(30));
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
        if !self.snapshot.auto_paste {
            return self.review();
        }
        let Some(window) = self.target.clone() else {
            // Keep the text for review, but say why it was not pasted.
            self.snapshot.error = "Original window unavailable. Use Copy.".into();
            return self.review();
        };
        // Keep delivery inside the cancellable job. A new socket connection
        // must never restart delivery or discard a clipboard error.
        let (tx, updates) = mpsc::channel(1);
        let Some(guard) = self.guard else {
            return self.review();
        };
        let text = self.document.text().to_owned();
        let desktop = self.desktop.clone();
        let handle = tokio::spawn(async move {
            let result = timeout(
                Duration::from_secs(3),
                delivery::deliver(&text, true, Some(&window), &desktop, guard, false),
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
        let desktop = request.desktop.valid();
        match request.action {
            Watch | Status => {}
            Revoke => {
                if self.job.is_some() || self.pending.is_some() {
                    self.reset(Idle);
                    self.publish("state");
                }
                privacy::revoke_microphone()?;
            }
            Stop | Toggle if self.pending.is_some() => {
                self.reset(Idle);
                self.publish("state");
            }
            Confirm => {
                ensure!(
                    request.session.is_some() && self.pending.is_some(),
                    "No matching microphone request"
                );
                let guard = self.guard.context("Missing session")?;
                guard.check_overlay(&self.desktop, request.session).await?;
                ensure!(
                    self.deadline.is_some_and(|d| Instant::now() < d),
                    "Request expired"
                );
                privacy::allow_microphone()?;
                let language = self.pending.take().context("Request expired")?;
                self.snapshot.state = Starting;
                self.publish("state");
                self.record(language);
            }
            Toggle | Start if self.job.is_none() && self.pending.is_none() => {
                // Serialize starts with the updater's last idle check. Existing
                // recordings can still stop and the updater can query status.
                let guard = fs::File::create(ipc::directory()?.join("update.lock"))?;
                guard.try_lock_shared().context("Update in progress")?;
                let language = request.language.unwrap_or(self.default);
                self.begin(language, request.auto_paste, desktop).await?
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
                    self.snapshot.state == Completed && !self.document.text().is_empty(),
                    "No completed transcript"
                );
                let result = timeout(
                    Duration::from_secs(3),
                    delivery::deliver(
                        self.document.text(),
                        request.action == Paste,
                        self.target.as_ref(),
                        &desktop.or(&self.desktop),
                        self.guard.context("Missing session")?,
                        self.private,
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
        let Some(job) = self.job.as_mut() else {
            let Some(deadline) = self.deadline else {
                return std::future::pending().await;
            };
            tokio::time::sleep_until(deadline).await;
            self.reset(Idle);
            self.publish("state");
            return;
        };
        // Every job is bounded. Prefer the deadline even when audio is
        // continuously queued and recv() would immediately succeed.
        let deadline = self.deadline.expect("active job has a deadline");
        let event = tokio::select! {
            biased;
            _ = tokio::time::sleep_until(deadline) => {
                if self.snapshot.state == Listening && let Some(stop) = job.stop.take() {
                    let _ = stop.send(());
                    self.snapshot.auto_paste = false;
                    self.snapshot.error = "120-minute limit reached. Review the text.".into();
                    self.finalizing();
                } else {
                    self.fail("Dictation timed out".into());
                }
                return;
            }
            event = job.updates.recv() => event,
        };
        match event {
            None => self.fail("Recognition worker disconnected".into()),
            Some(Event::Delivered(Ok(()))) => {
                self.reset(Idle);
                self.publish("state");
            }
            Some(Event::Delivered(Err(error))) => {
                self.snapshot.error = error.to_string();
                self.review();
            }
            Some(Event::Listening(started)) if self.snapshot.state == Starting => {
                self.deadline = Some(started + CAPTURE_LIMIT);
                self.snapshot.state = Listening;
                self.publish("state");
            }
            Some(Event::Level(level, ms)) if self.snapshot.state == Listening => {
                self.snapshot.level = level;
                self.snapshot.capture_ms = ms;
                self.publish("audio_level");
            }
            Some(Event::Partial(u)) => {
                self.snapshot.update(u, &mut self.document);
                self.publish("transcript");
            }
            Some(Event::Finished(Err(e))) => self.fail(e.to_string()),
            Some(Event::Finished(Ok(u))) => {
                self.snapshot.update(u, &mut self.document);
                if self.document.text().trim().is_empty() {
                    return self.fail("No speech detected".into());
                }
                if self.auto && self.snapshot.confirmed {
                    self.last = self.snapshot.language.clone();
                    if let Ok(path) = language_path()
                        && let Some(dir) = path.parent()
                    {
                        let _ = fs::create_dir_all(dir).and_then(|_| fs::write(path, &self.last));
                    }
                }
                self.paste_or_review();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_transcript_survives_revisions_and_capture_failure() {
        let mut service = Service::new(Language::Auto);
        service.snapshot.auto_paste = true;
        let prefix = "mañana 日本語 ".repeat(10_000);
        let update = |frozen: &str, text: &str| Update {
            frozen: frozen.into(),
            text: text.into(),
            language: "es".into(),
            confirmed: true,
        };
        for frame in [
            update("", "provisional"),
            update(prefix.trim_end(), "un borrador"),
            update("", "fin"),
        ] {
            service.snapshot.update(frame, &mut service.document);
        }
        service.fail("Microphone disconnected.".into());
        let preview = service.response(Action::Watch, true);
        assert!(preview.is_final && !preview.auto_paste && !preview.error.is_empty());
        assert!(preview.text.starts_with("… ") && preview.text.ends_with(" fin"));
        assert!(preview.text.len() <= 4100);
        assert_eq!(
            service.response(Action::Status, true).text,
            format!("{prefix}fin")
        );
        service.reset(State::Idle);
        assert!(service.response(Action::Status, true).text.is_empty());
    }

    #[test]
    fn automatic_delivery_without_a_window_explains_review() {
        let mut service = Service::new(Language::Auto);
        service.snapshot.auto_paste = true;
        let update = Update {
            frozen: "".into(),
            text: "hola".into(),
            language: "es".into(),
            confirmed: true,
        };
        service.snapshot.update(update, &mut service.document);
        service.paste_or_review();
        let result = service.response(Action::Status, true);
        assert!(result.state == State::Completed && result.is_final && result.auto_paste);
        assert!(!result.can_paste && service.job.is_none());
        assert_eq!(result.error, "Original window unavailable. Use Copy.");
        assert_eq!(result.text, "hola");
    }

    #[tokio::test]
    async fn continuous_audio_cannot_extend_capture_or_trigger_paste_at_the_limit() {
        let mut service = Service::new(Language::Auto);
        let (tx, updates) = mpsc::channel(2);
        service.snapshot.state = State::Starting;
        service.deadline = Some(Instant::now() + Duration::from_secs(1));
        service.snapshot.auto_paste = true;
        let (stop, stopped) = oneshot::channel();
        service.job = Some(Recording {
            updates,
            stop: Some(stop),
            handle: tokio::spawn(std::future::pending()),
        });
        let started = Instant::now();
        tx.send(Event::Listening(started)).await.unwrap();
        service.next().await;
        assert_eq!(service.deadline, Some(started + Duration::from_secs(7200)));
        tx.send(Event::Level(0.5, 123)).await.unwrap();
        service.next().await;
        assert_eq!(service.snapshot.capture_ms, 123);
        assert_eq!(service.deadline, Some(started + CAPTURE_LIMIT));
        service.deadline = Some(Instant::now() - Duration::from_secs(1));
        tx.send(Event::Level(0.9, 456)).await.unwrap();
        service.next().await;
        assert!(service.snapshot.state == State::Finalizing);
        stopped.await.unwrap();
        assert!(!service.snapshot.auto_paste);
        assert!(!service.snapshot.error.is_empty());
        assert!(service.deadline.unwrap() > Instant::now());
        tx.send(Event::Finished(Ok(Update {
            frozen: "".into(),
            text: "hola".into(),
            language: "es".into(),
            confirmed: true,
        })))
        .await
        .unwrap();
        service.auto = false;
        service.next().await;
        service.next().await;
        assert!(service.snapshot.state == State::Completed);
        assert_eq!(service.document.text(), "hola");
        assert!(service.job.is_none());
    }
}

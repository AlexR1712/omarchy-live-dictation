//! Synchronous, single-session inference. Run on the recognition worker.
use anyhow::{Context, Result, anyhow, ensure};
use sha2::{Digest, Sha256};
use std::{fmt::Write, fs::File, io::Read, path::Path};
use tinyasr::{Event, Session, Vad, VadState, Word};

const RATE: usize = tinyasr::SAMPLE_RATE as usize;
// Bound recognizer state and replay work independently of session duration.
const WINDOW: usize = RATE * 30;
const OVERLAP: usize = RATE * 2;
const PACK: [&str; 4] = ["en", "es", "it", "pt"];
const VAD_FRAME: usize = 512;
const STEPS: [usize; 4] = [RATE, 2 * RATE, 5 * RATE, 10 * RATE];

fn read_model(dir: &Path, name: &str) -> Result<Vec<u8>> {
    let digest = include_str!("../models.sha256")
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, file)| *file == name)
        .context("Missing model hash")?
        .0;
    let mut data = Vec::new();
    // Bound the read even if a model was replaced by an oversized file.
    let path = dir.join(name);
    ensure!(path.is_file(), "Missing {name}. Run model setup.");
    File::open(path)
        .and_then(|f| f.take(48 * 1024 * 1024).read_to_end(&mut data))
        .with_context(|| format!("Cannot read {name}. Run model setup."))?;
    let mut checksum = String::with_capacity(64);
    for byte in Sha256::digest(&data) {
        write!(checksum, "{byte:02x}")?;
    }
    ensure!(
        checksum == digest,
        "Invalid {name} checksum. Run model setup."
    );
    Ok(data)
}

pub struct Models {
    asr: tinyasr::Models,
    detector: Option<(tinylid::Model, Vad)>,
}

impl Models {
    pub fn load(dir: &Path, language: &str) -> Result<Self> {
        ensure!(
            language == "auto" || PACK.contains(&language),
            "Unsupported language"
        );
        let vad = read_model(dir, "vad.bin")?;
        let mut asr = tinyasr::Models::load(tinyasr::Files {
            asr: &read_model(dir, "asr.bin")?,
            vad: &vad,
        })
        .map_err(|e| anyhow!("Cannot load recognizer: {e}"))?;
        ensure!(
            PACK.iter().all(|lang| asr.langs().contains(lang)),
            "Wrong ASR pack"
        );
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        asr.set_threads(threads.min(4));
        let detector = if language == "auto" {
            let lid = tinylid::Model::from_bytes(&read_model(dir, "lid.bin")?)
                .map_err(|e| anyhow!("Cannot load language identifier: {e}"))?;
            // The ASR session doesn't expose its VAD decisions. Keep an independent
            // stream so silence doesn't advance the language decision clock.
            let vad = Vad::from_onnx(&vad).map_err(|e| anyhow!("Cannot load VAD: {e}"))?;
            Some((lid, vad))
        } else {
            None
        };
        Ok(Self { asr, detector })
    }
}

#[derive(Debug, PartialEq)]
enum Route<'a> {
    Keep,
    Confirm(&'a str),
    Compare(Vec<&'a str>),
}

fn route<'a>(ranked: &[(&'a str, f32)], samples: usize, confirmed: bool, stop: bool) -> Route<'a> {
    let threshold: f32 = match samples / RATE {
        0 => 2.0,
        1 => 0.85,
        2..=4 => 0.75,
        5..=9 => 0.60,
        _ => 0.50,
    };
    let threshold = if confirmed {
        threshold.max(0.80)
    } else if stop {
        threshold.min(0.60)
    } else {
        threshold
    };
    let Some(&(lang, probability)) = ranked.first() else {
        return Route::Keep;
    };
    if PACK.contains(&lang) && probability >= threshold {
        return Route::Confirm(lang);
    }
    if stop && !confirmed {
        // As in Telegram's live recognizer, "other" is a reason to skip
        // rerouting. The running decoder can still have a valid transcript.
        if lang == "other" && probability >= 0.60 {
            return Route::Keep;
        }
        let candidates: Vec<_> = ranked
            .iter()
            .filter(|(code, p)| PACK.contains(code) && *p >= 0.10)
            .map(|&(code, _)| code)
            .collect();
        if !candidates.is_empty() {
            return Route::Compare(candidates);
        }
    }
    Route::Keep
}

struct Pause {
    cut: usize,
    speech_at: usize,
    retry: bool,
}

struct Detector<'a> {
    lid: &'a tinylid::Model,
    vad_model: &'a Vad,
    vad: VadState,
    speech: Vec<f32>,
    processed: usize,
    included: usize,
    evaluated: usize,
    pause: Option<Pause>,
}

impl<'a> Detector<'a> {
    fn feed(&mut self, audio: &[f32]) {
        while self.processed + VAD_FRAME <= audio.len() {
            let start = self.processed;
            self.processed += VAD_FRAME;
            let probability = self
                .vad_model
                .chunk(&mut self.vad, &audio[start..self.processed]);
            if probability > 0.5 && self.speech.len() < WINDOW {
                // A brief breath might precede a switch. Wait for evidence
                // from the following words before breaking the sentence.
                if self.pause.is_none()
                    && self.speech.len() >= RATE
                    && start - self.included >= 4 * VAD_FRAME
                {
                    self.pause = Some(Pause {
                        cut: self.included.midpoint(start),
                        speech_at: self.speech.len(),
                        retry: false,
                    });
                }
                // Recover the onset missed during VAD warm-up, without duplicating
                // samples between adjacent speech regions.
                let first = start.saturating_sub(4 * VAD_FRAME).max(self.included);
                self.speech.extend_from_slice(&audio[first..self.processed]);
            }
            if probability > 0.5 {
                self.included = self.processed;
            }
        }
    }

    fn paused(&self) -> bool {
        let quiet = self.processed - self.included;
        (self.speech.len() >= RATE / 4 && quiet >= 20 * VAD_FRAME)
            || (self.processed >= 20 * RATE && quiet >= 5 * VAD_FRAME)
    }

    fn reset(&mut self) {
        self.speech.clear();
        self.processed = 0;
        self.included = 0;
        self.evaluated = 0;
        self.pause = None;
    }

    fn switch_after_pause(&mut self, current: &str, stop: bool) -> Option<(usize, &'a str)> {
        let pause = self.pause.as_mut()?;
        let recent = &self.speech[pause.speech_at..];
        let needed = if stop {
            RATE * 3 / 4
        } else if pause.retry {
            2 * RATE
        } else {
            RATE * 3 / 2
        };
        if recent.len() < needed {
            return None;
        }
        let probs = self
            .lid
            .restrict(&self.lid.predict(recent, tinylid::Mode::Fast), &PACK);
        let &(lang, confidence) = self.lid.top(&probs, 1).first()?;
        let threshold = if recent.len() >= 2 * RATE { 0.75 } else { 0.85 };
        // Keep the original split point for a plausible but uncertain switch.
        // Moving it to a later pause would drop the start of the next phrase.
        if !stop && current != lang && confidence < threshold && !pause.retry {
            pause.retry = true;
            return None;
        }
        let cut = pause.cut;
        self.pause = None;
        (current != lang && PACK.contains(&lang) && confidence >= threshold).then_some((cut, lang))
    }

    fn decide(&mut self, confirmed: bool, stop: bool) -> Route<'a> {
        let len = self.speech.len();
        let step = STEPS.iter().any(|&n| self.evaluated < n && n <= len);
        let pause = !confirmed
            && len >= RATE
            && len - self.evaluated >= RATE / 2
            && self.processed - self.included >= RATE / 2;
        let due = if stop {
            !confirmed && len >= RATE / 2
        } else {
            step || pause
        };
        if !due {
            return Route::Keep;
        }
        self.evaluated = len;
        let lid = self.lid;
        let probs = lid.restrict(&lid.predict(&self.speech, tinylid::Mode::Fast), &PACK);
        route(&lid.top(&probs, PACK.len() + 1), len, confirmed, stop)
    }
}

#[derive(Default)]
struct Transcript {
    text: String,
    committed: usize,
    // Byte and sample offsets at the first word of the replay tail.
    split: Option<(usize, usize)>,
    last_end: usize,
}

impl Transcript {
    fn append(&mut self, words: impl IntoIterator<Item = Word>) {
        for word in words {
            if !word.join && !self.text.is_empty() {
                self.text.push(' ');
            }
            self.text.push_str(&word.text);
        }
    }

    fn commit(&mut self, words: Vec<Word>) {
        self.text.truncate(self.committed);
        for word in words {
            let start = (word.start * RATE as f32).round() as usize;
            if self.split.is_none() && !word.join && (WINDOW - OVERLAP..WINDOW).contains(&start) {
                self.split = Some((self.text.len(), start));
            }
            self.last_end = (word.end * RATE as f32).round() as usize;
            self.append([word]);
        }
        self.committed = self.text.len();
    }

    // If speech runs through the window edge, reprocess the last words with
    // their continuation. Never publish the same words on both sides.
    fn rollover(&mut self, samples: usize) -> usize {
        if let Some((bytes, start)) = self.split {
            self.text.truncate(bytes);
            return start;
        }
        self.last_end
            .max(samples.saturating_sub(OVERLAP))
            .min(samples)
    }

    fn apply(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Partial { open, tail } => {
                    self.text.truncate(self.committed);
                    self.append(open.into_iter().chain(tail));
                }
                Event::Replace(words) => {
                    *self = Self::default();
                    self.commit(words);
                }
                Event::Commit(words) => self.commit(words),
                Event::Language(_) | Event::Eou { .. } => {}
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    // Newly frozen text is sent once. Only the current phrase can be revised.
    pub frozen: String,
    pub text: String,
    pub language: String,
    pub confirmed: bool,
}

fn join(text: &mut String, phrase: &str) {
    if !phrase.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(phrase);
    }
}

#[derive(Default)]
pub struct Document {
    text: String,
    stable: usize,
}

impl Document {
    pub fn apply(&mut self, update: &Update) {
        self.text.truncate(self.stable);
        join(&mut self.text, &update.frozen);
        self.stable = self.text.len();
        join(&mut self.text, &update.text);
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

pub struct Engine<'a> {
    models: &'a tinyasr::Models,
    session: Session<'a>,
    detector: Option<Detector<'a>>,
    confirmed: bool,
    transcript: Transcript,
    previous: Option<(String, bool)>,
    frozen: String,
    audio: Vec<f32>,
    finished: bool,
}

impl<'a> Engine<'a> {
    pub fn new(models: &'a Models, language: &str, initial: &str) -> Result<Self> {
        let auto = language == "auto";
        ensure!(auto || PACK.contains(&language), "Unsupported language");
        let detector = if auto {
            let (lid, vad_model) = models
                .detector
                .as_ref()
                .context("Automatic detection requires lid.bin")?;
            Some(Detector {
                lid,
                vad_model,
                vad: VadState::new(),
                speech: vec![],
                processed: 0,
                included: 0,
                evaluated: 0,
                pause: None,
            })
        } else {
            None
        };
        Ok(Self {
            models: &models.asr,
            session: if auto {
                Self::multilingual(&models.asr, initial)
            } else {
                Session::new(&models.asr, &[language], Default::default())
            },
            previous: None,
            detector,
            confirmed: !auto,
            transcript: Transcript::default(),
            frozen: String::new(),
            audio: vec![],
            finished: false,
        })
    }

    fn multilingual(models: &'a tinyasr::Models, hint: &str) -> Session<'a> {
        // Until tinylid has enough speech, let the recognizer compare all four
        // languages. The last language only seeds its provisional stream.
        Session::new(
            models,
            &PACK,
            tinyasr::Options {
                start_lang: hint.to_owned(),
                low_cpu: true,
                ..Default::default()
            },
        )
    }

    fn recognize(&mut self, chunk: &[f32], stop: bool) {
        self.audio.extend_from_slice(chunk);
        let mut input = chunk;
        let mut boundary = false;
        if let Some(detector) = &mut self.detector {
            detector.feed(&self.audio);
            boundary = detector.paused();
            let was_confirmed = self.confirmed;
            let current = self.session.lang();
            let langs = if self.confirmed
                && let Some((cut, lang)) = detector.switch_after_pause(current, stop || boundary)
            {
                // A short gap is not a hard sentence break. Only re-decode
                // the prefix if the words on the other side changed language.
                let mut prefix = Transcript::default();
                let words = tinyasr::Transcription::new(
                    self.models,
                    &self.audio[..cut],
                    &[current],
                    tinyasr::DEFAULT_BEAM,
                );
                prefix.append(words.flatten());
                if !prefix.text.is_empty() {
                    join(&mut self.frozen, &prefix.text);
                    self.previous = Some((current.to_owned(), true));
                }
                self.audio.drain(..cut);
                detector.reset();
                detector.vad = VadState::new();
                detector.feed(&self.audio);
                detector.evaluated = detector.speech.len();
                vec![lang]
            } else {
                match detector.decide(self.confirmed, stop || boundary) {
                    Route::Keep => vec![],
                    Route::Confirm(lang) => {
                        self.confirmed = true;
                        vec![lang]
                    }
                    Route::Compare(candidates) => candidates,
                }
            };
            if !langs.is_empty() && (!was_confirmed || langs != [self.session.lang()]) {
                self.session = Session::new(self.models, &langs, Default::default());
                self.transcript = Transcript::default();
                input = &self.audio;
            }
        }
        self.transcript.apply(self.session.push(input));
        let rollover = self.audio.len() >= WINDOW && !boundary;
        if stop || boundary || rollover {
            self.transcript.apply(self.session.finish());
            self.transcript.text.truncate(self.transcript.committed);
        }
        if !stop && (boundary || rollover) {
            let cut = if rollover {
                self.transcript.rollover(self.audio.len())
            } else {
                self.audio.len()
            };
            if !self.transcript.text.is_empty() {
                join(&mut self.frozen, &self.transcript.text);
                self.previous = Some(self.language());
            }
            self.audio.drain(..cut);
            self.transcript = Transcript::default();
            if let Some(detector) = &mut self.detector {
                detector.reset();
                if rollover {
                    detector.vad = VadState::new();
                    detector.feed(&self.audio);
                }
                self.session = Self::multilingual(self.models, self.session.lang());
                self.confirmed = false;
            } else {
                self.session =
                    Session::new(self.models, &[self.session.lang()], Default::default());
            }
            if !self.audio.is_empty() {
                self.transcript.apply(self.session.push(&self.audio));
            }
        }
    }

    fn language(&self) -> (String, bool) {
        if !self.confirmed
            && self.transcript.text.is_empty()
            && let Some(previous) = &self.previous
        {
            return previous.clone();
        }
        let language = if self.confirmed {
            self.session.lang()
        } else {
            "auto"
        };
        (language.to_owned(), self.confirmed)
    }

    fn update(&mut self) -> Update {
        let (language, confirmed) = self.language();
        Update {
            frozen: std::mem::take(&mut self.frozen),
            text: self.transcript.text.clone(),
            language,
            confirmed,
        }
    }

    pub fn push(&mut self, pcm: &[i16]) -> Result<Option<Update>> {
        ensure!(!self.finished, "Session already finished");
        let before = self.transcript.text.clone();
        let language = self.language();
        let chunk: Vec<_> = pcm.iter().map(|&s| s as f32 / 32768.0).collect();
        self.recognize(&chunk, false);
        let changed = !self.frozen.is_empty()
            || self.transcript.text != before
            || self.language() != language;
        Ok(changed.then(|| self.update()))
    }

    pub fn finish(&mut self) -> Result<Update> {
        ensure!(!self.finished, "Session already finished");
        self.finished = true;
        self.recognize(&[], true);
        Ok(self.update())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_thresholds_and_switch_hysteresis() {
        for (seconds, threshold) in [(1, 0.85), (2, 0.75), (5, 0.60), (10, 0.50)] {
            let vote = |p| route(&[("pt", p)], seconds * RATE, false, false);
            assert_eq!(vote(threshold - 0.01), Route::Keep);
            assert_eq!(vote(threshold), Route::Confirm("pt"));
        }
        let vote = |p| route(&[("it", p)], 5 * RATE, true, false);
        assert_eq!(vote(0.79), Route::Keep);
        assert_eq!(vote(0.80), Route::Confirm("it"));
    }

    #[test]
    fn stop_limits_comparison_to_supported_candidates() {
        let ranked = [("other", 0.48), ("es", 0.33), ("en", 0.10), ("pt", 0.09)];
        assert_eq!(route(&ranked, RATE, false, false), Route::Keep);
        assert_eq!(
            route(&ranked, RATE, false, true),
            Route::Compare(vec!["es", "en"])
        );
        assert_eq!(
            route(&[("it", 0.6)], RATE / 2, false, true),
            Route::Confirm("it")
        );
    }

    #[test]
    fn uncertain_language_keeps_the_live_decoder() {
        for stop in [false, true] {
            for confirmed in [false, true] {
                for p in [0.60, 0.85, 1.0] {
                    let scores = [("other", p), ("es", 1.0 - p)];
                    assert_eq!(route(&scores, RATE, confirmed, stop), Route::Keep);
                }
                assert_eq!(route(&[], RATE, confirmed, stop), Route::Keep);
            }
        }
    }

    #[test]
    fn partials_replace_and_commits_preserve_join_flags() {
        let word = |text: &str| Word {
            text: text.into(),
            join: text == "!",
            start: 0.,
            end: 0.,
        };
        let mut transcript = Transcript::default();
        transcript.apply(vec![
            Event::Commit(vec![word("Así")]),
            Event::Partial {
                open: vec![word("es")],
                tail: vec![word("esto")],
            },
        ]);
        assert_eq!(transcript.text, "Así es esto");
        transcript.apply(vec![Event::Partial {
            open: vec![word("será")],
            tail: vec![],
        }]);
        assert_eq!(transcript.text, "Así será");
        transcript.apply(vec![Event::Commit(vec![word("será"), word("!")])]);
        assert_eq!(transcript.text, "Así será!");
        transcript.apply(vec![Event::Replace(vec![word("¡Así"), word("será!")])]);
        assert_eq!(transcript.text, "¡Así será!");
    }

    #[test]
    fn rejects_unsupported_language_before_loading_models() {
        assert!(
            matches!(Models::load(Path::new(""), "de"), Err(e) if e.to_string() == "Unsupported language")
        );
    }
}

//! Synchronous, single-session inference. Run on the recognition worker.
use anyhow::{Context, Result, anyhow, ensure};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};
use tinyasr::{Event, Session, Vad, VadState, Word};

const RATE: usize = tinyasr::SAMPLE_RATE as usize;
pub const MAX_SAMPLES: usize = RATE * 120;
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
    ensure!(
        format!("{:x}", Sha256::digest(&data)) == digest,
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

fn route<'a>(
    ranked: &[(&'a str, f32)],
    samples: usize,
    confirmed: bool,
    stop: bool,
) -> Result<Route<'a>> {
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
    let &(lang, probability) = ranked.first().context("No language scores")?;
    if PACK.contains(&lang) && probability >= threshold {
        return Ok(Route::Confirm(lang));
    }
    if stop && !confirmed {
        ensure!(
            lang != "other" || probability < 0.60,
            "Language outside the English, Spanish, Italian and Portuguese pack. Try a manual language."
        );
        let candidates: Vec<_> = ranked
            .iter()
            .filter(|(code, p)| PACK.contains(code) && *p >= 0.10)
            .map(|&(code, _)| code)
            .collect();
        if !candidates.is_empty() {
            return Ok(Route::Compare(candidates));
        }
    }
    Ok(Route::Keep)
}

struct Detector<'a> {
    lid: &'a tinylid::Model,
    vad_model: &'a Vad,
    vad: VadState,
    audio: Vec<f32>,
    speech: Vec<f32>,
    processed: usize,
    included: usize,
    evaluated: usize,
}

impl<'a> Detector<'a> {
    fn feed(&mut self, chunk: &[f32]) {
        self.audio.extend_from_slice(chunk);
        while self.processed + VAD_FRAME <= self.audio.len() && self.speech.len() < 30 * RATE {
            let start = self.processed;
            self.processed += VAD_FRAME;
            let probability = self
                .vad_model
                .chunk(&mut self.vad, &self.audio[start..self.processed]);
            if probability > 0.5 {
                // Recover the onset missed during VAD warm-up, without duplicating
                // samples between adjacent speech regions.
                let first = start.saturating_sub(4 * VAD_FRAME).max(self.included);
                self.speech
                    .extend_from_slice(&self.audio[first..self.processed]);
                self.included = self.processed;
            }
        }
    }

    fn decide(&mut self, confirmed: bool, stop: bool) -> Result<Route<'a>> {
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
            return Ok(Route::Keep);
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

    fn apply(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Partial { open, tail } => {
                    self.text.truncate(self.committed);
                    self.append(open.into_iter().chain(tail));
                }
                Event::Replace(words) => {
                    self.text.clear();
                    self.append(words);
                    self.committed = self.text.len();
                }
                Event::Commit(words) => {
                    self.text.truncate(self.committed);
                    self.append(words);
                    self.committed = self.text.len();
                }
                Event::Language(_) | Event::Eou { .. } => {}
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub text: String,
    pub language: String,
    pub confirmed: bool,
}

pub struct Engine<'a> {
    models: &'a tinyasr::Models,
    session: Session<'a>,
    detector: Option<Detector<'a>>,
    confirmed: bool,
    transcript: Transcript,
    samples: usize,
    finished: bool,
}

impl<'a> Engine<'a> {
    pub fn new(models: &'a Models, language: &str, initial: &str) -> Result<Self> {
        let auto = language == "auto";
        let start = if auto { initial } else { language };
        ensure!(PACK.contains(&start), "Unsupported language");
        let detector = if auto {
            let (lid, vad_model) = models
                .detector
                .as_ref()
                .context("Automatic detection requires lid.bin")?;
            Some(Detector {
                lid,
                vad_model,
                vad: VadState::new(),
                audio: vec![],
                speech: vec![],
                processed: 0,
                included: 0,
                evaluated: 0,
            })
        } else {
            None
        };
        Ok(Self {
            models: &models.asr,
            session: Session::new(&models.asr, &[start], Default::default()),
            detector,
            confirmed: !auto,
            transcript: Transcript::default(),
            samples: 0,
            finished: false,
        })
    }

    fn recognize(&mut self, chunk: &[f32], stop: bool) -> Result<()> {
        let mut input = chunk;
        if let Some(detector) = &mut self.detector {
            detector.feed(chunk);
            let langs = match detector.decide(self.confirmed, stop)? {
                Route::Keep => vec![],
                Route::Confirm(lang) => {
                    self.confirmed = true;
                    vec![lang]
                }
                Route::Compare(candidates) => candidates,
            };
            if !langs.is_empty() && langs != [self.session.lang()] {
                // Replay is synchronous. Nothing from the previous route can be
                // published while its replacement is being decoded.
                self.session = Session::new(self.models, &langs, Default::default());
                self.transcript = Transcript::default();
                input = &detector.audio;
            }
        }
        self.transcript.apply(self.session.push(input));
        // A confirmed route has no more decisions after the last scheduled check.
        if stop
            || (self.confirmed
                && self
                    .detector
                    .as_ref()
                    .is_some_and(|d| d.evaluated >= STEPS[STEPS.len() - 1]))
        {
            self.detector = None;
        }
        Ok(())
    }

    fn update(&self) -> Update {
        Update {
            text: self.transcript.text.clone(),
            language: self.session.lang().to_owned(),
            confirmed: self.confirmed,
        }
    }

    pub fn push(&mut self, pcm: &[i16]) -> Result<Option<Update>> {
        ensure!(!self.finished, "Session already finished");
        ensure!(
            pcm.len() <= MAX_SAMPLES - self.samples,
            "Dictation exceeds two minutes"
        );
        self.samples += pcm.len();
        let before = self.update();
        let chunk: Vec<_> = pcm.iter().map(|&s| s as f32 / 32768.0).collect();
        self.recognize(&chunk, false)?;
        let after = self.update();
        Ok((before != after).then_some(after))
    }

    pub fn finish(&mut self) -> Result<Update> {
        ensure!(!self.finished, "Session already finished");
        self.finished = true;
        self.recognize(&[], true)?;
        self.transcript.apply(self.session.finish());
        self.transcript.text.truncate(self.transcript.committed);
        Ok(self.update())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_thresholds_and_switch_hysteresis() {
        for (seconds, threshold) in [(1, 0.85), (2, 0.75), (5, 0.60), (10, 0.50)] {
            let vote = |p| route(&[("pt", p)], seconds * RATE, false, false).unwrap();
            assert_eq!(vote(threshold - 0.01), Route::Keep);
            assert_eq!(vote(threshold), Route::Confirm("pt"));
        }
        let vote = |p| route(&[("it", p)], 5 * RATE, true, false).unwrap();
        assert_eq!(vote(0.79), Route::Keep);
        assert_eq!(vote(0.80), Route::Confirm("it"));
    }

    #[test]
    fn stop_limits_comparison_to_supported_candidates() {
        let ranked = [("other", 0.48), ("es", 0.33), ("en", 0.10), ("pt", 0.09)];
        assert_eq!(route(&ranked, RATE, false, false).unwrap(), Route::Keep);
        assert_eq!(
            route(&ranked, RATE, false, true).unwrap(),
            Route::Compare(vec!["es", "en"])
        );
        assert_eq!(
            route(&[("it", 0.6)], RATE / 2, false, true).unwrap(),
            Route::Confirm("it")
        );
        assert!(route(&[("other", 0.90)], RATE, false, true).is_err());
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

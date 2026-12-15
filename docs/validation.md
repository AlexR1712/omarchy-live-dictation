# Validation

Tested on Omarchy 4.6.1-1, Quickshell 0.3.2.r7.g2b4501a-15, PipeWire 1.6.12, AMD Ryzen 7 5800X and 32 GiB RAM. Rust 1.100.1, release profile with thin LTO. [Pinned engine](engine.md) and [models and fixtures](models.md).

## Reproduce

From the repository, use a stable Rust toolchain including rustfmt and Clippy, Git, Python 3, FFmpeg, Bash and GNU coreutils. `scripts/test` without SAMPLES runs the offline checks after fetching any missing build dependencies. The audio suite uses the four downloaded FLEURS clips. No audio files are tracked.

```sh
scripts/models
samples=$(mktemp -d)
scripts/samples "$samples"
SAMPLES="$samples" scripts/test
```

The additional desktop checks use jq, desktop-file-utils and the installed Omarchy tools.

```sh
tests/desktop
tests/pipewire "$samples/es.wav"
tests/clipboard "$samples/en.wav"
plugin/tests/preview
plugin/tests/wayland
```

The Wayland check briefly shows an overlay. Keep the focused window and monitor unchanged while it runs. The clipboard test requires Sway, foot, wl-clipboard and wtype. The desktop installation check uses an isolated home, Omarchy's backend scripts and stand-ins for shell registration and systemd.

## Results

- Engine unit tests passed for confidence thresholds, uncertain language decisions, stop fallback, partial revisions, punctuation and invalid languages. Formatting and Clippy passed for this crate. The pinned tinyasr source emits an upstream unused-field warning.
- Model setup passed checksum, failure, cleanup, recovery and repeat-install checks. Service tests passed for four languages, silence, missing and damaged models, private socket permissions, duplicate service refusal, microphone failure, guarded actions, cancellation, child cleanup, snapshots, clipboard failures, changed focus and single delivery.
- The bilingual check concatenated the Spanish and English clips in both orders, then repeated Spanish to English with the silence trimmed to about 320 ms. It checks both language decisions, phrase order, and words on both sides of the switch. Each clip has a different speaker. These tests do not establish single-speaker accuracy.
- The detector classified 1.6–2.4 seconds of the Spanish fixture as `other`. Stopping during that excerpt returned text with the language unconfirmed. Inserting it between Spanish and English preserved all three parts. A separate 50-second real-time PipeWire run repeated the sequence three times and finished in English with all three repetitions intact.
- Both shortcut modes pasted once with the original window focused. Cancellation, review mode and a changed target kept the clipboard untouched in the simulated service tests.
- PipeWire routed a Spanish clip in real time between two isolated ports. The service emitted nonzero levels, revised text and a confirmed Spanish result. A separate English run used the user-installed plugin, backend adapter and a temporary service with an isolated PipeWire recorder. The overlay stayed on the focused monitor, retained window focus and disappeared on dismissal. Neither test sampled physical microphones.
- The Quickshell preview tested markup as plain text, malformed and stale frames, replacement, control actions and opaque fallback. Inspected dark, light, right-to-left and long text previews. The Wayland smoke test exercised disconnect, reconnect and dismissal. The installed plugin loaded a watcher in the running Omarchy shell.
- In isolated headless Sway, a real Wayland clipboard and a disposable foot terminal received exactly the final transcript. The test adapts Hyprland's active-window query and universal paste to Sway and wtype. It does not execute the live desktop's Hyprland key dispatch.
- Local install and upgrade passed. The isolated desktop check covered cancellation, keeping and purging models, offline removal, restoring the previous backend, clearing a previously unset selection and preserving a replacement backend. It checked that a symlinked model directory prevents purge and that unrelated files survive.

## Resource footprint

The x86-64 release at `29ec507` used **44.5 MiB on disk** including its four-language model pack. The installed files totaled 46,656,589 bytes. The Rust executable accounted for 2.9 MiB. The rest of the application includes the Quickshell plugin, translations, desktop entries, helpers, systemd units and installation metadata. The count excludes shared system dependencies, user preferences, source checkout, compiler and build cache. It measures file lengths, which can differ from filesystem block usage.

### Model storage comparison

| Dictation setup | Model files | Size on disk |
| --- | --- | ---: |
| **Live Dictation** | [Recognition, voice activity and language detection](models.md#sources-and-notices) for English, Spanish, Italian and Portuguese | **41.5 MiB** |
| [Voxtype on Omarchy 4.6.1](https://github.com/omacom/omarchy/blob/9cf54d3968224fa84cb3e8e8c326b62a0f6f4a6c/default/voxtype/config.toml#L37-L46) | Default [Whisper Base English](https://huggingface.co/ggerganov/whisper.cpp/blob/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.en.bin) | 141.1 MiB |
| [Hex](https://github.com/anomalyco/hex/tree/052ae25d9447cf07989c53bf9e3c34b4c981383b#speech-models) | [Parakeet v3 Q8_0](https://github.com/anomalyco/hex/blob/052ae25d9447cf07989c53bf9e3c34b4c981383b/src/transcription/artifacts.rs#L39-L45), a multilingual option | 705.3 MiB |

Live Dictation’s three files total 43,566,415 bytes. That saves about 71% against the 147,964,211-byte Whisper file and 94% against the 739,508,576-byte Parakeet file. The comparison covers model storage only. Language coverage and quantization vary. Smaller options exist, including [Whisper Tiny Q5_1](https://huggingface.co/ggerganov/whisper.cpp/blob/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-tiny-q5_1.bin) at 30.7 MiB. These sizes do not establish relative accuracy, speed or RAM use.

### Memory and idle CPU

| Live Dictation workload | Measurement |
| --- | ---: |
| Idle service with Auto models loaded | 89.1 MiB RSS |
| Idle service and overlay watcher together, shared pages apportioned | 86.7 MiB PSS |
| Service peak while dictating the 8.4-second Spanish fixture via PipeWire | 128.3 MiB RSS |

The idle processes accumulated no additional user or system CPU ticks during a 60-second sample at 100 ticks per second. The daily update timer starts a separate process only when due. The overlay runs in the shared Omarchy shell, whose memory is excluded along with PipeWire and the recorder. RSS counts resident pages in full. PSS divides shared pages among the processes using them, so the combined PSS can be lower than the service RSS alone.

To repeat the idle check with the installed service and watcher, wait for model loading to finish and leave dictation idle. The following commands read only file sizes and process counters.

```sh
models=${LIVE_DICTATION_MODELS:-${XDG_DATA_HOME:-$HOME/.local/share}/live-dictation/models}
wc -c "$models"/{asr,vad,lid}.bin
wc -c "$HOME/.local/bin/live-dictation"
getconf CLK_TCK
sample_dictation() {
    for pid in $(pgrep -x live-dictation); do
        echo "PID $pid"
        grep -E '^(Rss|Pss):' "/proc/$pid/smaps_rollup"
        awk '{print "CPU ticks", $14 + $15}' "/proc/$pid/stat"
    done
}
sample_dictation
sleep 60
sample_dictation
```

For the active measurement, a fresh service ran [the isolated PipeWire fixture](../tests/pipewire). Sampling `VmRSS` every 100 ms during playback and checking `VmHWM` in `/proc/$server/status` after completion both yielded 131,360 KiB. The [longer runs](#long-sessions) below cover silence and repeated speech.

## Visual regression checks

The offscreen gallery covers 27 states including the one-time permission prompt and edge cases such as silence, manual language, mixed-direction text, a missing paste destination, recovered text, failed delivery and service disconnect. At standard spacing the Stop button previously moved 64 logical pixels to the right on the first word. It now stays at the same coordinates. The Cancel target also stayed fixed across startup, capture and finalization. Checked the 320-pixel Spanish and Arabic layouts and a 296 × 400 layout with a 24-pixel base font and reduced motion. The installed preview stayed on the focused monitor without stealing focus. See [reproduction commands](visual-design.md#reproduce-the-visual-checks).

## Long sessions

- An accelerated deadline test queues a meter frame at expiry, checks that the stop signal wins and verifies manual review of the final text. The service tests simulate continuous audio during lock, sleep, shell failure and loss of the overlay. They check that the recorder exits and nothing is delivered. The clipboard spy checks recorder exit before accepting text.

- The fixture suite places 120 seconds of silence between Spanish and English clips. The resulting 134.94 seconds are tested both as a file and through an accelerated simulated recorder. The session stays active until Stop and pastes both phrases exactly once. A manual English test offsets the clip to cross the 30-second decoder boundary mid-sentence.
- A separate real-time run sent the same long fixture through isolated PipeWire ports. The service completed after an explicit stop with both phrases present. Sampled resident memory was 130,792 KiB at 20 and 125 seconds and 131,508 KiB at 135 seconds.
- A 134.19-second file repeated 4.97 seconds of English speech 27 times with outer silence trimmed. All 27 opening phrases and 27 occurrences of “satellite” survived. Sampled resident memory stabilized near 124 MiB. These observations cover a short synthetic workload. They do not predict accuracy, sustained CPU usage or memory for every machine.
- A unit test exercises a multilingual document over 100 KB, preview truncation, correction of the last phrase, recovery after input failure and clearing on reset.

## Demo timings

The [demo](../README.md#demo) shows medians from seven runs of its 2.30-second English voice clip on a Ryzen 7 5800X. After one warm-up run, the engine received 40 ms blocks at playback speed in Auto mode with the models already loaded.

| Measurement | Median | What the timer covers |
| --- | ---: | --- |
| First text | 699 ms | From the start of the audio to the first nonempty partial result |
| Final text | 64 ms | From the end of the audio to the final result |
| ASR inference | 496 ms | Time spent in the recognizer across the clip, including finalization |

Recognition runs as audio arrives, so these times overlap. The test excludes microphone capture, overlay rendering and paste.

## File inference measurements

One local release CLI run per clip, automatic mode with all four languages available, no pacing. Times are measured from the start of the file command, including model loading and FFmpeg startup. First update is the first partial JSON frame. Peak RSS uses Linux wait4 resource usage. The ratio divides total processing time by clip duration. These are observations on four read-speech examples, not a microphone latency or accuracy benchmark.

| Detected language | Audio | First update | Final | Ratio | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Spanish | 8.40 s | 369 ms | 2.01 s | 0.24 | 119 MiB |
| English | 6.54 s | 332 ms | 1.51 s | 0.23 | 120 MiB |
| Italian | 15.84 s | 353 ms | 5.22 s | 0.33 | 132 MiB |
| Portuguese | 11.82 s | 358 ms | 3.57 s | 0.30 | 134 MiB |

All four languages were correctly confirmed. Spanish preserved the name Aristarco. English contracted “you are” to “you're”. Portuguese had wording errors in the second clause.

## Remaining desktop checks

Use a disposable editor and a non-sensitive utterance. Confirm physical microphone onset, quiet speech, different accents, room noise and long pauses. Verify Alt + Space, Right Alt and AltGr after selecting the backend. Confirm Paste in a GUI editor and terminal, change the active window before Paste, and verify that Cancel leaves the destination and clipboard untouched. Check frame pacing under load, monitor hotplug and mixed DPI. Check the 120-minute cutoff with a virtual input in real time. Check cancellation on physical lock and suspend with disposable speech. Stop manually before locking if you need to preserve the text.

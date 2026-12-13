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

## Visual regression checks

The offscreen gallery covers 26 states and edge cases including silence, manual language, mixed-direction text, a missing paste destination, recovered text, failed delivery and service disconnect. At standard spacing the Stop button previously moved 64 logical pixels to the right on the first word. It now stays at the same coordinates. The Cancel target also stayed fixed across startup, capture and finalization. Checked the 320-pixel Spanish and Arabic layouts and a 296 × 400 layout with a 24-pixel base font and reduced motion. The installed preview stayed on the focused monitor without stealing focus. See [reproduction commands](visual-design.md#reproduce-the-visual-checks).

## Long sessions

- The fixture suite places 120 seconds of silence between Spanish and English clips. The resulting 134.94 seconds are tested both as a file and through an accelerated simulated recorder. The session stays active until Stop and pastes both phrases exactly once. A manual English test offsets the clip to cross the 30-second decoder boundary mid-sentence.
- A separate real-time run sent the same long fixture through isolated PipeWire ports. The service completed after an explicit stop with both phrases present. Sampled resident memory was 130,792 KiB at 20 and 125 seconds and 131,508 KiB at 135 seconds.
- A 134.19-second file repeated 4.97 seconds of English speech 27 times with outer silence trimmed. All 27 opening phrases and 27 occurrences of “satellite” survived. Sampled resident memory stabilized near 124 MiB. These observations cover a short synthetic workload. They do not predict accuracy, sustained CPU usage or memory for every machine.
- A unit test exercises a multilingual document over 100 KB, preview truncation, correction of the last phrase, recovery after input failure and clearing on reset.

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

Use a disposable editor and a non-sensitive utterance. Confirm physical microphone onset, quiet speech, different accents, room noise and long pauses. Verify Alt + Space, Right Alt and AltGr after selecting the backend. Confirm Paste in a GUI editor and terminal, change the active window before Paste, and verify that Cancel leaves the destination and clipboard untouched. Check frame pacing under load, monitor hotplug and mixed DPI. Check hour-long sessions and suspend behavior. Never rely on screen locking to cancel a session.

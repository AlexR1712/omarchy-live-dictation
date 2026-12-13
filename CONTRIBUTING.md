# Contributing to Live Dictation

You can build and test the Rust service on Linux without installing the desktop plugin. See [the architecture](docs/architecture.md) for the path from audio capture to delivery and [the engine notes](docs/engine.md) for language detection and replay.

Write documentation, examples and screenshot captions in English. Keep the desktop translations and multilingual recognition fixtures intact.

## Build and test

Use current stable Rust with Cargo, rustfmt and Clippy, a system linker, Git, Bash, GNU coreutils, gzip, OpenSSH and Python 3. From the repository root run

```sh
scripts/test
```

This fetches pinned Rust sources into `.deps/`, checks formatting and lint, builds in release mode and runs unit, model setup, signed update and isolated service checks. On Omarchy it also runs the offscreen overlay preview. Without `SAMPLES`, tests that require speech recordings are skipped. For a focused Rust test after setup, use `cargo test --locked --release engine::`.

## Exercise real speech

Install curl, GNU tar and FFmpeg. The following commands download [verified models and four public FLEURS recordings](docs/models.md) into a temporary directory. Keep the same shell for subsequent checks.

```sh
work=$(mktemp -d)
export LIVE_DICTATION_MODELS="$work/models"
export SAMPLES="$work/samples"
scripts/models
scripts/samples "$SAMPLES"
scripts/test
target/release/live-dictation transcribe "$SAMPLES/en.wav" --json
```

The service tests use a fake recorder and delivery commands. File transcription prints the transcript to stdout. Use public fixtures or invented text for logs, screenshots and bug reports. Keep recordings, weights and local state outside the repository.

## Dependency updates

Dependabot checks Cargo and GitHub Actions weekly. Review updates and their upstream notices before merging. After a lockfile change, run `scripts/notices > THIRD-PARTY-NOTICES.txt` and review the diff. If CI finds stale notices on a pull request, it provides a proposed replacement in the `proposed-notices` artifact. Pull request jobs have read-only repository access.

Update tinyasr and tinylid manually. The manifests under `crates/` mirror their upstream Cargo.toml files with a single added library path so dependency tools can resolve the graph before setup. Keep them aligned with the commits and source digests in `scripts/sources`, the downloads in `scripts/models` and the [model notes](docs/models.md).

## Check desktop behavior

On Omarchy, choose the checks relevant to your change. Run these from the same checkout after the release build. Install desktop-file-utils for launcher validation.

| Command | Coverage |
| --- | --- |
| `LANGUAGE_CODE=en plugin/tests/preview "$work/preview.png"` | Render sample text offscreen |
| `plugin/tests/preview --gallery "$work/gallery"` | Check and render all [overlay states](docs/visual-design.md) |
| `tests/desktop` | Install, upgrade, select and remove in a temporary home |
| `tests/pipewire "$SAMPLES/es.wav"` | Route a fixture between temporary PipeWire nodes without the hardware microphone |
| `tests/clipboard "$SAMPLES/en.wav"` | Deliver to a disposable terminal inside headless Sway |
| `plugin/tests/wayland` | Briefly show a mock overlay on the active monitor and check focus and reconnect |

See [validation](docs/validation.md) for desktop dependencies and remaining manual checks. For live tests use a disposable editor and non-sensitive speech. Copy and Paste overwrite the clipboard. Stop or cancel before locking the screen.

Describe the behavior you changed, how to reproduce it and which checks you ran. Include a regression test where practical. Distinguish fixture results from checks with a physical microphone or real shortcuts.

# Working on Live Dictation

Start with [CONTRIBUTING.md](CONTRIBUTING.md) for the build and isolated tests. Run commands from the repository root. On a fresh checkout, run `scripts/sources` before direct Cargo commands. The pinned checkouts in `.deps/` are generated inputs. Change pins in the scripts and keep model hashes and [source notes](docs/models.md) in sync.

Write repository documentation in English. Preserve localized interface strings and multilingual test coverage.

## Where to work

- `src/main.rs` defines the CLI. `src/ipc.rs` and `src/service.rs` own the private socket and session lifecycle. Keep [the protocol](docs/architecture.md), `plugin/Snapshot.js` and `tests/service.py` aligned.
- `src/audio.rs` supervises capture and file decoding. `src/engine.rs` handles [language decisions, replay and assembly](docs/engine.md). Keep inference off the Tokio control loop.
- `src/delivery.rs` guards clipboard and paste. `share/` contains the shortcut adapter, launcher and systemd unit. `scripts/desktop` manages installation and backend selection. Keep standalone removal in `share/live-dictation-uninstall` aligned with both installation paths and `tests/desktop`.
- `share/live-dictation-update` defines the release layout shared with `scripts/package`. Keep `scripts/desktop`, the standalone uninstaller and [release instructions](docs/release.md) in sync. Use `python3 tests/update.py` for isolated tests with disposable signing keys. Keep release private keys outside the checkout.
- `plugin/` contains the Quickshell service and overlay. Keep strings in `plugin/i18n/`. Check [visual behavior](docs/visual-design.md) with `plugin/tests/preview`.

## Invariants

- One session owns capture and finalization. Cancel must release capture and invalidate late events. Keep audio queues and replay windows bounded even during continuous speech or silence.
- Apply each frozen prefix once. Replace the current hypothesis. Preserve earlier text across language switches and window boundaries. Manual language stays fixed. Watchers receive bounded previews, while status and delivery use the full document.
- Reject stale actions and out-of-order snapshots. On reconnect accept the fresh snapshot. Render plain text, preserve keyboard focus and keep audio levels separate from recording state.
- Automatically deliver only finalized text. Recovered partials require explicit review. Check the original window and process for paste. Never interpolate transcripts into shell commands or log speech content. Keep recognition offline.

Use `scripts/test` and report skipped checks. Include the fixture suite for recognition or lifecycle changes. Use temporary homes, runtime directories and mock devices for automated tests. Keep the live microphone, clipboard, shortcuts, running service and desktop settings untouched unless the task calls for changing them. Keep publication and repository visibility changes separate from local development.

# Omarchy Live Dictation

![Live Spanish transcript in the Omarchy overlay](docs/overlay.png)

Dictate into a compact overlay on the focused monitor. Speak, stop and let the Omarchy shortcut paste the final text into the original window. Launch from the app menu to review before pasting. Recognition runs locally in English, Spanish, Italian and Portuguese. The overlay leaves keyboard focus with the destination app.

This is a working preview tested on Omarchy 4.6.1. [Validation](docs/validation.md) covers the tests run and the remaining hardware and shortcut checks. The screenshot uses sample text.

## Install

Use an Omarchy desktop session with Git, current stable Rust and Cargo, a linker, Bash, curl, gzip, jq, PipeWire's `pw-record`, `wl-clipboard` and the standard Omarchy shell. Put `~/.local/bin` on the session PATH. FFmpeg is needed for file transcription and audio tests.

```sh
scripts/models
scripts/desktop install
```

The first command downloads and verifies the [models](docs/models.md). The second fetches pinned Rust sources, builds the release binary, adds the **Live Dictation** launcher, enables the shell plugin and starts a systemd user service at graphical login. No root privileges are needed. The microphone opens only during recording. Your existing dictation backend stays selected.

Open the destination app and launch **Live Dictation** with **Super + Space**. Wait for the live microphone and level meter. **Auto** means language detection is on. **Auto · ES** means Spanish was detected for the current phrase. You can switch languages after a pause. Select the square to finish or the × to discard.

### Optional global shortcuts

Run `scripts/desktop select` to make Live Dictation the default. Omarchy stops the previous backend and reloads Hyprland. The script remembers which backend to restore on removal.

| Omarchy default | Action |
| --- | --- |
| Alt + Space | Start or finish dictation |
| Hold Right Alt | Record while held, release to finish. On AltGr layouts Omarchy may delay activation. |

The shortcut adapter requests automatic paste. If focus changes or delivery fails, the text stays available for review. To always review, create the file `~/.config/live-dictation/review` with the commands below. Remove that file to restore automatic paste.

```sh
mkdir -p ~/.config/live-dictation
touch ~/.config/live-dictation/review
```

For a personal binding with manual review, invoke `live-dictation toggle` directly. For example, add this to your Omarchy Lua bindings with a free key combination.

```lua
o.bind("SUPER + SHIFT + D", "Live dictation", "live-dictation toggle")
```

## Commands

| Command | Purpose |
| --- | --- |
| `live-dictation start --language es` | Choose `auto`, `en`, `es`, `it` or `pt` for one session. The default is automatic. |
| `live-dictation toggle` | Start or stop. Add `--auto-paste` to the starting command for guarded automatic paste. |
| `live-dictation stop` | Stop capture and refine the text |
| `live-dictation cancel` | Discard the current session |
| `live-dictation copy` / `paste` | Deliver a completed transcript once |
| `live-dictation dismiss` | Close a result or error |
| `live-dictation status` / `watch` | Print a snapshot or stream live JSON, including transcript text |
| `omarchy-shell alexr1712.live-dictation preview` | Show a four-second demo of the installed overlay without recording or pasting. Returns `busy` if the overlay is in use or disconnected. |
| `live-dictation transcribe audio.wav --json` | Transcribe a local file with partial updates. Omit `--json` for just the final text. |

### Privacy and limits

- [tinyasr and tinylid](docs/engine.md) run on the CPU. In Auto, each phrase starts with all four languages available. A brief pause between languages helps preserve the boundary. A change in the middle of a word or a single borrowed word can still be misheard.
- Recordings finalize for manual review at two minutes. Results clear after five minutes, on dismissal, on successful delivery or when a new session begins. The service keeps audio and text in memory and saves only the last confident language as dictation data. It keeps no transcript history.
- Copy and Paste replace the clipboard. Clipboard history tools can retain the text. Paste checks the original Hyprland window and process before copying and again before requesting Omarchy's universal paste. It cannot verify the original field or tab within a window, or eliminate a race with a focus change. Use Copy when unsure.
- Stop or cancel before locking the desktop. Locking the screen or disconnecting the overlay does not cancel the service.

## Maintenance

Rerun both installation commands to upgrade. When an upgrade replaces overlay code, the installer restarts the Omarchy shell to clear cached QML. The bar may briefly disappear. Applications stay open.

`scripts/desktop remove` removes the launcher, adapter, binary, plugin and service, restoring the previous backend if Live Dictation is still selected. Omarchy backs up the plugin. Models and the language preference remain under the XDG data and state directories in `live-dictation/`.

If the overlay is missing, check `systemctl --user status live-dictation`, `live-dictation status`, and `omarchy plugin list`. Run `scripts/models --check` for model errors and restart the service after replacing models. For silence check the input and mute state with `wpctl status` and `wpctl get-volume @DEFAULT_AUDIO_SOURCE@`.

## Development

```sh
scripts/sources
cargo build --release --locked
scripts/test
```

Use `mise exec rust@stable -- cargo …` if Rust is installed through mise without a default version. See [tests and measurements](docs/validation.md), [service protocol](docs/architecture.md), [overlay design](docs/visual-design.md) and [roadmap](docs/roadmap.md).

This repository has no selected project license. Models and upstream source trees are excluded. Review [third-party terms](docs/models.md) before distributing binaries or weights.

# Live Dictation for Omarchy

Dictate into the focused app and see your words as you speak. Live Dictation runs offline on your CPU and detects English, Spanish, Italian and Portuguese automatically.

[Install](#install) · [Upgrade](#upgrade) · [Uninstall](#uninstall) · [Contribute](CONTRIBUTING.md)

## Demo

Unmute the 36-second demo to hear the switch from English to Spanish in a single dictation session.

https://github.com/user-attachments/assets/660ba6b2-c9fa-4e1c-a8d3-c25dc1c85f8e

[Download MP4 (3.6 MiB)](docs/demo.mp4) · [Keyboard shortcuts](#dictate) · [Recognition timings](docs/validation.md#demo-timings)

The demo uses scripted text and synthetic speech to show both shortcuts and automatic language detection.

## Features

**Four languages in 44.5 MiB on disk.** That includes the app, the Omarchy overlay and all three models. The models alone take 41.5 MiB, about **71% less storage** than the Whisper Base English model in Omarchy’s default Voxtype setup. [See the model comparison and RAM measurements](docs/validation.md#resource-footprint).

**Working preview** tested on Omarchy 4.6.1. See [validation and limitations](docs/validation.md) for test conditions.

- **Auto by default.** Switch languages in the same session. A brief gap between phrases helps the detector recognize the change.
- **Up to 120 minutes per dictation.** At the limit, the microphone stops and the transcript stays open for review without automatic paste. File transcription has no such limit.
- **Offline recognition.** Dictation needs no account or API key. A separate timer [checks for updates](#upgrade) daily. The service opens the microphone only during recording and keeps no transcript history.

## Install

**Manual setup required.** Use the steps below from a separate checkout. The marketplace manifest loads the overlay only. Running `omarchy plugin add` would reserve the plugin directory without installing the speech service or models, and the installer refuses to overwrite an existing plugin.

Use a standard Omarchy session with Git, current stable Rust and Cargo, a linker, Bash, curl, gzip, jq, Python 3, OpenSSH, flock, notify-send, PipeWire, wl-clipboard with `wl-copy --sensitive`, systemd with `busctl` and the Omarchy shell with `omarchy-shell lock isLocked`. The uninstaller uses Gum and Omarchy’s floating terminal. Make sure `~/.local/bin` is on the desktop session’s PATH. FFmpeg is optional for file transcription and tests.

```sh
git clone https://github.com/AlexR1712/omarchy-live-dictation.git
cd omarchy-live-dictation
scripts/models
scripts/desktop install
```

For a specific version, extract the `live-dictation-vX.Y.Z-source.tar.gz` asset from [Releases](https://github.com/AlexR1712/omarchy-live-dictation/releases) and run the last two commands in its top-level directory. This archive includes the Rust dependencies for an offline `cargo build --release --frozen`. Model setup needs a separate download on first use.

Already have a checkout? Run the last two commands from its root. Setup downloads about 36 MiB of [compressed models](docs/models.md), fetches pinned Rust sources and builds the app. Installation adds two launchers, a Quickshell plugin and a systemd user service. It leaves the current dictation backend selected. No root access is needed.

To check the installed overlay without recording, run

```sh
omarchy-shell alexr1712.live-dictation preview
```

The demo appears for four seconds. It returns `busy` if the overlay is already in use or reconnecting.

## Dictate

**First use after installing or upgrading to 1.1.** Choose **Allow and record** on the overlay once. This starts the requested recording and saves your choice for future sessions, including after a reboot. Closing the prompt, releasing Right Alt before approval or waiting 20 seconds cancels the request without opening the microphone. The launcher or Alt + Space is easiest for the first use. Run `live-dictation revoke` to stop active capture and ask again next time. File transcription never needs microphone permission.

Focus an editor. Press **Super + Space**, launch **Live Dictation** and speak when the meter appears. Select the square to finish or the × to discard. The launcher gives you a chance to review the result before you choose Copy or Paste.

To use Omarchy’s dictation shortcuts, opt in from the checkout with

```sh
scripts/desktop select
```

This records the prior backend, selects Live Dictation and reloads Hyprland’s bindings.

| Shortcut | Behavior |
| --- | --- |
| **Alt + Space** | Press once to begin and again to stop and paste. |
| **Right Alt** | Hold to record and release to paste. AltGr layouts may delay activation. |

Releasing Right Alt or pressing Alt + Space a second time stops the recorder before final refinement, clipboard access or paste. If the target window or process changes, the transcript stays open for review. The focus check cannot distinguish tabs or fields within one window. Check the destination before stopping.

For manual review with shortcuts, run the following commands. Remove the `review` file to restore automatic paste.

```sh
mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/live-dictation"
touch "${XDG_CONFIG_HOME:-$HOME/.config}/live-dictation/review"
```

### Private mode and sensitive apps

The service reads preferences at the start of each dictation. To always review before delivery and ask Wayland to serve the clipboard only once, enable private mode with

```sh
dir="${XDG_CONFIG_HOME:-$HOME/.config}/live-dictation"
mkdir -p "$dir"
touch "$dir/private"
```

Remove the `private` file to turn it off. This setting leaves the one-time microphone permission intact. A clipboard manager can consume the first request, and some apps, especially XWayland clients, need multiple requests. Use ordinary review mode if one-shot paste is incompatible with your app.

To require manual review only in specific applications, put one Hyprland window class per line in `$dir/review-apps`. For example, use `foot` to review before pasting into that terminal. Matching ignores ASCII case, blank lines and lines starting with `#`. Unknown classes require review when the list contains entries. Check the focused class with `hyprctl activewindow -j | jq -r .class`. No window titles are stored.

## Privacy and limits

- `Auto · EN` means English was detected for the current phrase. Short words, switches without pauses and continuous speech across a decoder boundary can still produce recognition or punctuation errors.
- Locking Omarchy or preparing for sleep cancels an active recording, including finalization and automatic delivery. The service checks every half second and cancels if the desktop stops answering or the overlay disappears during recording. It also clears completed private-mode results on lock. Stop before locking to keep your words. These checks cannot guarantee an instantaneous stop or retract text already copied.
- Text accumulates in memory until delivery, dismissal, cancellation or replacement by a new session. Review results expire after five minutes. If an input error interrupts speech, the app offers the latest available text for review. Unsaved text cannot survive a service restart.
- Copy and Paste replace the Wayland clipboard. Live Dictation marks clipboard content sensitive, but history tools may still retain it. The service remembers the last confidently detected language on disk. Read the [privacy notes](SECURITY.md) before sharing diagnostics.

## Commands

| Command | Purpose |
| --- | --- |
| `live-dictation start --language en` | Force one session to use `en`, `es`, `it` or `pt`. Omit the option for Auto. |
| `live-dictation toggle` | Start or stop with review. Add `--auto-paste` at start for guarded delivery. |
| `live-dictation stop` / `cancel` | Finish recognition or discard the session. |
| `live-dictation copy` / `paste` / `dismiss` | Copy, paste or close a completed result. |
| `live-dictation status` | Print session metadata. Add `--include-text` for the full transcript. |
| `live-dictation watch` | Stream session metadata. Add `--include-text` for a bounded text preview. |
| `live-dictation transcribe audio.wav --json` | Transcribe a local file using FFmpeg. Omit `--json` for just the final text. |
| `live-dictation license` | Print the GPL and third-party notices offline. |

## Upgrade

The user timer checks GitHub Releases daily and sends one notification per new stable version. Automatic installation is **off by default**. Private repositories require an authenticated GitHub CLI (`gh auth login`). Public releases work without credentials. If your installation predates this feature, update the source checkout and rerun `scripts/models` and `scripts/desktop install` once.

| Command | Effect |
| --- | --- |
| `live-dictation update --check` | Check for a release without downloading the app. |
| `live-dictation update` | Verify and install the latest compatible signed release now. |
| `live-dictation update --auto on` | Install updates during daily checks when idle. |
| `live-dictation update --auto off` | Return to notifications only. |

Finish or dismiss any dictation first. An unattended update waits until a future daily check if the service is busy. Updates preserve preferences, models and the selected dictation backend. Changed overlay files trigger an Omarchy shell restart. The bar may briefly disappear. If activation fails, the updater restores the previous files and attempts to restart that version.

To stop scheduled network checks entirely, run `systemctl --user disable --now live-dictation-update.timer`. Use `enable --now` to resume. Check `journalctl --user -u live-dictation-update.service` for failures. Only [packaged releases](docs/release.md#signed-desktop-updates) are offered. You can still build from source to try unreleased changes.

## Uninstall

Press **Super + Space** and select **Uninstall Live Dictation**, or run `live-dictation-uninstall` in a terminal. The menu starts on **Cancel**. It works even after you delete this checkout.

| From the checkout | Effect |
| --- | --- |
| `scripts/desktop remove` | Remove the app, launchers, service and plugin. Keep downloaded models and preferences. |
| `scripts/desktop remove --purge` | Also delete the three default model files, saved language, microphone permission, review settings, private mode and automatic installation preference. |

These two commands run without a prompt. If Live Dictation is still selected, removal restores the previous backend or clears the selection if there was none. A different backend selected later stays in place. Omarchy keeps a plugin backup. Custom model directories, unrelated files and the source checkout are left alone.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Shortcut does nothing | `omarchy default dictation` should print `live-dictation`. Run `scripts/desktop select` to enable it. |
| Missing or outdated overlay | Check `omarchy plugin list` and try the demo above. If necessary, run `omarchy restart shell` while idle. |
| Recording will not start | Check that the desktop is unlocked, `omarchy-shell lock isLocked` prints `false`, and `omarchy-shell alexr1712.live-dictation observing ready` prints `true`. |
| No sound | Inspect the default source with `wpctl status` and `wpctl get-volume @DEFAULT_AUDIO_SOURCE@`. |
| Missing model or service | Run `scripts/models --check` and `systemctl --user is-active live-dictation.service`. Rerun setup if needed. |
| Paste unavailable | Return to the original window or choose Copy. The target must still be focused. |

## Development

Start with [CONTRIBUTING.md](CONTRIBUTING.md) for an isolated build and speech tests. Coding agents can use [AGENTS.md](AGENTS.md). The [architecture](docs/architecture.md), [recognition engine](docs/engine.md), [overlay design](docs/visual-design.md) and [upstream references](docs/research.md) explain how the parts fit together. See the [roadmap](docs/roadmap.md) for remaining work.

## License and attribution

Copyright © 2026 Live Dictation contributors. The original software and written documentation are licensed under the [GNU General Public License, version 3 or later](LICENSE) (`GPL-3.0-or-later`), without warranty. You may use, modify and redistribute them under those terms.

See the [licensing notes](docs/licensing.md) for the scope of this grant, [third-party notices](THIRD-PARTY-NOTICES.txt) for Rust dependencies and [model and sample credits](docs/models.md) for separately downloaded files. The demo media are excluded from the project license.

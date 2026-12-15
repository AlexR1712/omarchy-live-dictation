# Privacy and security

Live Dictation runs under your desktop account. After setup, recognition uses local files. The service receives audio from PipeWire and keeps the active recording window and transcript in memory. The service saves the last confidently detected language. A finished transcript is cleared after five minutes, on delivery, dismissal or a new session.

## Desktop boundaries

- The first microphone request needs explicit confirmation. Live Dictation stores this choice in `$XDG_CONFIG_HOME/live-dictation/microphone-allowed` (default config root `~/.config`). Use `live-dictation revoke` to withdraw it. This preference protects against accidental capture. Processes running as the same user remain trusted and can use the service, request transcript text or change preferences.
- Omarchy lock and logind sleep checks run before capture, periodically while recording, and before delivery. A lock, sleep or failed check cancels capture. Polling has a delay and may miss short transitions. Private mode also clears a pending review when a check fails. The service also verifies that the overlay is connected before starting and shows the current session during capture. The recorder stops before clipboard access. A 120-minute ceiling ends live capture even with continuous input and requires manual review.
- Global dictation shortcuts request automatic paste. Delivery checks the focused window address and PID, which cannot identify an input field or prevent every focus race. Use [review or private mode](README.md#private-mode-and-sensitive-apps) for sensitive destinations.
- Both Copy and Paste use the Wayland clipboard. The sensitive hint is voluntary, and a one-shot clipboard in private mode can still be read by the first requester. Clipboard managers, terminal scrollback, redirected CLI output and screenshots may retain text independently of the service.
- Installation fetches pinned Rust source revisions and checks model hashes. Review code before installing. A Quickshell service runs inside the desktop shell with the privileges of your account.

## Update checks

The separate user timer requests release metadata from GitHub once a day. GitHub receives normal network and client information. A private repository also requires GitHub CLI authentication. Audio, transcripts, clipboard contents and language preferences stay out of requests. Disable the timer to keep the installation offline after setup. See [upgrade controls](README.md#upgrade).

The installer pins the public release key in `share/release-signers`. The updater verifies an OpenSSH signature bound to the version and architecture before opening a bundle. Installing a signed update trusts its publisher with the privileges of your user account. Source installations trust the checkout and replace the pinned key. If the signing key is compromised, disable scheduled checks and reinstall from a verified checkout with a replacement key.

## Reporting a problem

For a suspected vulnerability, use the repository’s private security reporting option if available. Otherwise contact the maintainer privately before posting sensitive details. Describe impact, version and reproduction steps with invented text. Keep personal audio, credentials, clipboard contents and raw service output out of public issues.

For ordinary bug reports, this command prints only the state and language settings.

```sh
live-dictation status | jq '{state, mode, language, confirmed}'
```

Inspect any other diagnostic output before sharing it. In particular, `status` and `watch` with `--include-text` contain transcript text. Older versions before 1.1 exposed it by default.

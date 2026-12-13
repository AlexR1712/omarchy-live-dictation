# Privacy and security

Live Dictation runs under your desktop account. After setup, recognition uses local files. The service receives audio from PipeWire and keeps the active recording window and transcript in memory. The service saves the last confidently detected language. A finished transcript is cleared after five minutes, on delivery, dismissal or a new session.

## Desktop boundaries

- Local clients with access to the same account can use the private control socket, start capture and read snapshots. The overlay is an indicator. Closing the shell or locking the session does not guarantee capture has stopped.
- Global dictation shortcuts request automatic paste. Delivery checks the focused window address and PID, which cannot identify an input field or prevent every focus race. Disable automatic paste with [review mode](README.md#dictate) when switching between sensitive windows.
- Both Copy and Paste use the Wayland clipboard. Clipboard managers, terminal scrollback, redirected CLI output and screenshots may retain text independently of the service.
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

Inspect any other diagnostic output before sharing it. In particular, `status` and `watch` include transcript text by default.

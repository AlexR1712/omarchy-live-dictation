# Live dictation architecture

The Rust binary provides a foreground service, short-lived command clients and stand-alone file transcription. The Omarchy service plugin starts a watcher when enabled. The overlay explicitly requests the bounded transcript preview with `watch --include-text`. Omarchy's stock dictation bindings call the installed `omarchy-dictation-live-dictation` adapter, which passes `--auto-paste` on start or toggle unless review mode is configured.

```mermaid
flowchart LR
    Key[Omarchy or launcher] --> CLI[Command client]
    CLI --> Service[Session controller]
    Mic[PipeWire] --> Capture[16 kHz PCM]
    Capture --> Inference[Silero, tinylid and tinyasr]
    Capture --> Meter[Audio level]
    Inference --> Service
    Meter --> Service
    Service --> Watch[Quickshell overlay]
    Watch --> CLI
    Service -->|Guarded delivery| Clipboard[Wayland clipboard]
```

## Control protocol, version 1

The service owns `$XDG_RUNTIME_DIR/live-dictation/control.sock` (0600) under a private directory (0700). An exclusive file lock prevents two services from replacing each other's sockets. Each connection sends one UTF-8 JSON line of at most 1024 bytes, including the newline, within two seconds.

```json
{"action":"start","language":"auto"}
{"action":"watch","include_text":true}
{"action":"stop","session":1797124510052}
```

Use a new socket per command. Actions are listed in the [README](../README.md). Only the service control commands are available over IPC. Command clients also send `desktop`, with their `HYPRLAND_INSTANCE_SIGNATURE` as `hyprland` and `WAYLAND_DISPLAY` as `wayland`. The user unit can start before Hyprland exports these variables to systemd and would otherwise never see them. The service validates both values, keeps those of the start request for the session and lets a Copy or Paste request supply fresher ones. Without them, `hyprctl` and `wl-copy` inherit the service environment. A session guard rejects stale commands. The server returns a JSON snapshot or a `rejected` message. A watcher receives an initial snapshot and remains connected for subsequent frames. Ordinary CLI watchers can disconnect freely. The service separately checks the Omarchy overlay using `observing ready` before starting and `observing SESSION_ID` during active work. The second check requires a mapped card for this session. A new session gets one polling interval to map. A hidden, stale or disconnected overlay cancels capture. The overlay clears the live indicator on disconnect and retries with backoff.

Each snapshot carries `v`, `session`, `seq`, `event`, `state`, `text`, `final`, `mode`, `language`, `auto_paste`, `confirmed`, `level`, `capture_ms`, `can_paste` and `error`. The sequence increases within a service lifetime. Take the first snapshot on reconnect as authoritative. For one connection, replace the displayed text with each newer snapshot. Never append partial strings. Render plain text.

The controller applies the recognition worker’s frozen text once, then replaces the current provisional suffix. Since 1.1 the service returns an empty `text` field for control replies and for status and watch unless `include_text` is true. With that option, `watch` shows the last 4096 UTF-8 bytes of text, aligned to a character boundary and prefixed with an ellipsis when shortened. This bounds the cost of each audio-level frame and queued update. `status` returns the complete text on demand. Copy and Paste always use that complete document. File transcription with `--json` emits complete hypotheses and can generate large logs.

## Lifecycle and resources

- On first use the controller pauses in `consent` for up to 20 seconds. Only a `confirm` with the current session ID starts capture and persists permission. Stop, toggle, dismiss, cancel and timeout withdraw the pending request. Revocation clears the grant and cancels active capture. Permission is independent of clipboard preferences.
- The service queries Omarchy’s `lock isLocked` and logind’s `PreparingForSleep` before recording, at 500 ms intervals during consent, capture, finalization and private review, and before clipboard and paste operations. Queries have an 800 ms timeout. A difference over 100 ms between Linux uptime and monotonic elapsed time detects suspend across polls. Cancellation discards the in-flight job and never resumes it on unlock.
- Idle, starting, listening, finalizing, then completed or error. Only one recording or refinement runs at a time. An explicit cancel drops the session's receiver, aborts capture and clears the snapshot. The child supervisor kills and reaps the recorder. Old inference cannot publish into a new session.
- The controller runs on a Tokio current-thread runtime. A background worker warms the models at service startup without opening the microphone. One decoder at a time holds the cache. A new engine borrows the models for each session. See [engine details](engine.md) for confidence thresholds, VAD, replay and memory bounds.
- The capture task reads signed mono 16 kHz PCM from `pw-record`. It queues at most 200 chunks of 640 samples each. Backpressure on live input reports an error. Files use an FFmpeg pipe and can wait for the decoder. The first audio event replaces the 30-second startup deadline with a 120-minute deadline measured from recorder launch. Queued samples never extend it. At expiry, the service stops the recorder and refines the result for explicit review. Both automatic and manual stops wait for the recorder to exit before final refinement or clipboard delivery. The capture task reports an input failure after five seconds without data. Silence still produces samples and does not trigger this timeout. Final refinement has a separate 30-second deadline.
- Meter frames contain a normalized RMS value, sampled at most once per 34 ms, and a Unix millisecond timestamp. A latest-value channel coalesces these frames. A separate 64-frame broadcast channel carries state and transcript changes. A lagging watcher disconnects and must resynchronize. The service admits up to 32 clients.
- A completed result is available for five minutes. The default client requires explicit Copy or Paste. An `auto_paste` request on start or toggle enables a cancellable paste job on successful stop. Automatic delivery closes the overlay on success. If capture or refinement fails after speech was recognized, the overlay offers the most recent text for manual review with the error. This partial result never triggers automatic delivery. Text reaches `wl-copy --sensitive` through stdin. Private mode also requests `--paste-once` and always requires review. The service enforces the global review flag and optional per-class review list before enabling automatic delivery. Paste rechecks the active window address and PID before dispatching `o.universal_paste`. If an automatic paste has no original window, the result stays for review with an error instead of failing silently. Failure preserves the result for retry. A clipboard change may already have happened. The dispatcher cannot confirm receipt by an editor.

# Architecture

## Proposed components

- **Rust service:** owns session state, audio buffering, recognition, language detection, and a local control/event interface. Keeps models warm when practical.
- **Audio capture adapter:** PipeWire capture, initially evaluating `pw-record` output converted to the sample format expected by the pinned inference APIs.
- **Recognition engine:** tinyasr with the `en-es-it-pt` pack, Silero VAD, and optional tinypar paragraph formatting after the basic flow works.
- **Language identifier:** tinylid, a Whisper-tiny-derived encoder. Required in automatic mode.
- **Overlay:** QML/Quickshell integrated with the target Omarchy shell where its current plugin API supports it. Layer-shell and focus behavior require target verification.
- **Command adapter:** start, stop, toggle, cancel, and status commands suitable for Omarchy bindings.
- **Text delivery adapter:** use the target Omarchy paste mechanism after verifying its clipboard and focus semantics. Make automatic paste an explicit configuration choice.

```mermaid
flowchart LR
    Key[Shortcut] --> Control[Command adapter]
    Control --> Service[Rust session service]
    Mic[PipeWire audio] --> Service
    Service --> LID[tinylid language identification]
    LID --> Route[Language routing and replay]
    Route --> ASR[tinyasr transcription]
    ASR --> Events[Session events]
    Events --> UI[Live overlay]
    Events --> Final[Final text delivery]
```

## Overlay rendering and audio feedback

Follow the [visual specification](visual-design.md) for Telegram-inspired organic waves, frosted surfaces, transcript transitions, and reduced-effects behavior. Add a coalesced `audio_level` event independent of recognition updates; its proposed fields and delivery rules are specified there. Capture state, rather than animated wave motion, is authoritative for the recording indicator.

## Telegram-inspired language routing

The following policy was recorded during the preceding Telegram source investigation. Re-check the actual implementation at a pinned upstream revision before porting it; thresholds are not independently validated product defaults.

1. Begin in the last confidently detected supported language. On first run, use a configured initial language such as Spanish while detection proceeds.
2. Run tinylid as voiced audio grows. The recorded confidence schedule is 85% after 1 second of speech, 75% after 2 seconds, or 60% after 5 seconds.
3. Restrict language probabilities to the languages supported by installed ASR models, using upstream restriction semantics.
4. If a confident language differs from the current route, replay the buffered capture in that language and replace the provisional hypothesis. After confirmation, the recorded threshold for another language is 80%.
5. At stop, run a final language verdict if unconfirmed. The recorded fallback asks tinyasr to consider languages with at least 10% probability.
6. Persist the last confident language for the next session. Do not persist audio or transcript by default.

The router must serialize decisions and reject obsolete inference results. A session identifier plus a hypothesis revision prevents earlier-language output from overwriting a newer replay. Confirm upstream Session API semantics before choosing how to restart recognition and reconcile previously displayed sentences.

## Lifecycle and event contract

States: idle → starting → listening → finalizing → completed → idle. Cancel and error paths return to idle after resource cleanup. Only one capture is active; a new session cannot overlap finalization.

Proposed events: `state`, `language`, `transcript`, `completed`, and `error`. Each carries a protocol version, session identifier, and increasing sequence number. Transcript events carry the complete current text and a final flag so the UI can safely replace its display. Completion is delivered once; paste is a separate guarded action.

Prefer a Unix-domain socket below the user's runtime directory, with owner-only access. Specify framing and disconnect behavior before implementation. The overlay reconnects by requesting a current snapshot. Never interpret transcript text as shell commands or rich markup.

## Resource and privacy boundaries

Capture only during an active session. Bound audio queues and session duration; on slow inference or capture failure, report the condition and stop safely rather than growing memory indefinitely. Set the initial duration limit after CPU and memory measurements. Release capture processes on stop, cancellation, UI shutdown policy, and service exit.

Model downloads are a separate explicit setup step. Pin upstream revisions and verify artifact checksums. No network service is needed during dictation. Logs contain timing and state metadata by default, not audio or transcript content.

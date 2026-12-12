# Validation strategy

## Evidence boundaries

No implementation or new runtime validation is claimed by this documentation commit. Earlier source investigation informs the design, but source inspection is not execution evidence. Historical metrics must not be presented as measurements of this plugin.

| Area | Headless development host | Real Omarchy session |
| --- | --- | --- |
| Model loading and file-fed inference | Yes | Confirm performance |
| LID decisions and language replay | Yes | Confirm with microphone |
| Control protocol and lifecycle | Yes | Confirm integration |
| QML syntax | Partial; imports may be missing | Required |
| Overlay visibility, focus, monitor selection | No | Required |
| Shortcut and PipeWire microphone | No | Required |
| Clipboard and destination paste | No | Required |

## Meaningful scenarios

- Real Spanish recordings from multiple accents and English recordings, with provenance and permission recorded.
- Silence, background noise, very short speech, punctuation, and long pauses.
- First run without a saved language; a new session in a language different from the saved one.
- Low-confidence LID at stop, manual override, and languages outside the installed pack.
- Replay that changes provisional text without duplicates or stale updates.
- Cancellation during capture and finalization; repeated toggle; overlapping command attempts.
- Missing/corrupt models, failed microphone capture, slow inference, service disconnect, and overlay reconnect.
- Real target focus preservation, multi-monitor positioning, safe final paste, and unchanged destination after cancel.

## Measurements

Record machine, CPU, OS, dependency/model revisions, sample provenance, model load time, first provisional-text latency, update cadence, finalization latency, peak memory, and real-time factor. Define latency targets after baseline measurements. WER comparisons require a specified corpus, references, and normalization rules. Use synthetic fixtures for lifecycle edge cases, and label them separately from real-audio inference and desktop tests.

Never claim that file-fed tests validate the microphone or that syntax checks validate rendering. Release readiness requires both headless evidence and the real desktop flow.

## Visual acceptance

Use the [overlay visual specification](visual-design.md) for real-microphone animation, interrupted transitions, hypothesis replacement, scaling, blur fallback, reduced motion, and frame-pacing checks. These remain unexecuted until an Omarchy desktop is available.

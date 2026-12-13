# Telegram-inspired overlay visual specification

This document records design targets. The [implemented overlay](../plugin/DictationCard.qml) uses Omarchy’s shorter motion timings, a single provisional text style and atomic replacement. It uses native blur where available and an opaque fallback. See [validation](validation.md) for current evidence. Word-by-word fades and separate committed-span styling remain design ideas.

## Reference and scope

Reference Telegram Android revision: `4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7`.

- [VoiceLiveOverlay.java](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/VoiceLive/VoiceLiveOverlay.java): frosted transcript layer, typography, listening indicator, and lifecycle motion.
- [ChatActivityEnterView.java](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Components/ChatActivityEnterView.java): recording state integration and `RecordCircle`.
- [BlobDrawable.java](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Components/BlobDrawable.java): organic audio-reactive wave geometry.

Telegram's live-transcript layer is distinct from its recording button. The inspected integration describes an experimental feature activated for locked voice recording. Our desktop overlay opens on the configured shortcut as soon as the session starts; it does not require a touch lock gesture.

Recreate the visual behavior in QML/Quickshell rather than copying Android drawing APIs. Any future reuse of upstream code or assets requires license review and attribution.

## Visual composition

Use a compact floating panel on the active monitor, with a frosted background, subtle accent glow, a transcript column, a detected-language badge, and recording controls. Preserve the destination application's keyboard focus. Do not cover or blur the whole desktop by default.

Telegram renders its own underlying chat into a quarter-resolution RenderNode and applies a 30 dp blur, followed by a light or dark translucent tint. On Omarchy, evaluate a translucent layer-shell surface with compositor blur. Verify support and rules on the installed Hyprland version. QML cannot assume access to other applications' pixels. Provide an opaque frosted fallback when blur is unavailable or reduced effects are selected; do not capture desktop screenshots to simulate the background.

Telegram's reference typography is 24 dp with a maximum 560 dp column and 28 dp side margins. Treat these as visual proportions, not literal physical pixels on Linux. Adapt to Qt logical coordinates, display scaling, font metrics, and smaller monitors. Let the panel grow to a bounded height, then scroll with faded edges. Preserve manual scroll position until the user returns to the end.

## Audio-reactive elements

- Recording control: two translucent organic shapes around the microphone, following Telegram's 11- and 12-point BlobDrawable layers. Smooth the real microphone amplitude before deforming and scaling the shapes.
- Transcript indicator: three accent bars immediately after the final visible word. Follow the word as line wrapping changes; use low-amplitude idle breathing during silence and fold the bars away when capture ends.
- Keep geometry animation in the UI render loop. The inference service sends normalized audio levels independently of transcript updates; UI smoothness must not depend on recognition speed.
- Idle breathing is decorative. Recording status must come from actual capture state, never from animation progress. Disable expensive effects in reduced-motion mode and stop animation when hidden.

## Reference animation tokens

The following values come from the reference overlay's documented motion. They are initial targets, subject to desktop performance and accessibility validation.

| Element | Duration | Motion / easing | Delay |
| --- | --- | --- | --- |
| Backdrop entrance | 360 ms | Opacity and blur ramp; cubic Bézier (0.4, 0, 0.2, 1) | 0 |
| Transcript entrance | 460 ms | From +14 logical units; ease-out quint | 60 ms |
| Control capsule entrance | 520 ms | From +18 logical units and scale 0.92; ease-out quint | 120 ms |
| New text | 360 ms | Fade-in, ease-out cubic; 45 ms word stagger | Per word |
| Control press | 160 ms | Scale to 0.95; ease-out quint | 0 |
| Text and controls exit | 200 ms | Ease-in from current values | 0 |
| Backdrop exit | 300 ms | Fade from current values | 40 ms |

Telegram also describes exponential smoothing for text height and following scroll, with time constants of 140 ms and 120 ms. Use time-based animation rather than frame-count increments. Interruptions reverse or retarget from current values without snapping.

## Transcript updates

Render plain text. Newly added words may fade in, but replace revised recognition spans atomically; never animate an old hypothesis as if it were additional speech. A language replay replaces the provisional region using the latest session/revision identifiers. Stable text remains readable while provisional text has reduced emphasis with adequate contrast. Do not infer word stability merely from the final/non-final flag for the whole transcript; extend the protocol with a stable boundary only if the engine supplies reliable evidence.

Do not delay actual transcript updates to finish a stagger animation. For large revisions, coalesce transitions and favor readability over per-character effects. Retain the current snapshot when the UI reconnects.

## Desktop state behavior

| State | Presentation |
| --- | --- |
| Starting | Panel enters; loading message; no active microphone animation until capture begins |
| Listening, no text | Listening label, microphone feedback, language pending/last known explicitly indicated |
| Listening, text | Live transcript, audio-reactive indicator, detected language |
| Finalizing | Recording feedback stops immediately; distinct processing indicator while ASR refines text |
| Completed | Final text and configured confirmation/delivery action; close after the chosen completion policy |
| Cancelled | Exit animation; no text delivery |
| Error | Readable error and recovery action; no active-recording animation or automatic paste |

Telegram's Edit/Send capsule is a visual reference. Our controls must use dictation semantics such as Stop, Cancel, Copy, or Paste according to the final delivery policy; do not label a local paste action Send. Keep controls pointer-accessible without requiring keyboard focus, and provide keyboard control through global commands. Editing, if later added, needs an explicit focus transition and destination tracking.

## Architecture additions

Add a proposed `audio_level` event carrying session identifier, monotonic sequence, normalized level in [0, 1], and capture timestamp. Start with a maximum publication rate of 30 Hz, coalesce obsolete levels, and interpolate on the UI side. Measure the actual rate and overhead before fixing the default. Never send raw audio to the overlay.

Keep this event separate from reliable state/transcript delivery so level traffic cannot delay stop or cancellation. Ignore levels from older sessions and reset on capture stop or disconnect. A service snapshot includes the actual capture state, language confidence status, and latest transcript; stale levels must never keep the UI looking like it is recording.

## Acceptance on Omarchy

Verify the actual microphone drives the shapes and bars, silence does not look like speech, and finalization stops recording feedback. Exercise cancel and restart during every entrance/exit transition. Confirm provisional corrections and language replays do not duplicate or flicker text. Check focus preservation, monitor scaling, long transcripts, light/dark themes, blur-disabled fallback, reduced motion, and idle CPU usage.

Measure frame pacing while recognition runs, including slow CPU conditions. Compare a recording of the target overlay against Telegram's behavior before claiming visual fidelity. Source inspection alone does not establish a pixel-identical result.

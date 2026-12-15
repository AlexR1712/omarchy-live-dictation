# Live Dictation overlay

![Live Dictation with an English sample](../preview.png)

The overlay belongs to the focused monitor. [Service.qml](../plugin/Service.qml) maps a transparent Quickshell layer with no keyboard focus and restricts pointer input and native blur to the card. The card is centered in the usable width between Hyprland’s reserved edges. It leaves at least 14 spacing units above a bottom bar. On a 1080p display with a 26-pixel bottom bar and standard spacing, its bottom edge is 40 pixels above the screen edge.

## Layout contract

[DictationCard.qml](../plugin/DictationCard.qml) uses one width throughout the session, normally 432 logical pixels. It scales with the Omarchy theme and leaves horizontal margins on narrow screens. During capture the control row stays at the bottom and the transcript grows upward. The cancel and stop targets are 36 pixels square at default scale. Startup and finalization put progress in the Stop slot. Only that progress item rotates.

| State | What appears | Actions |
| --- | --- | --- |
| Starting | Microphone, startup label, progress | Cancel |
| Listening | Live level history, language mode, any provisional text | Cancel or Stop |
| Finalizing | Last hypothesis and a progress indicator | Cancel |
| Completed | Review header and final text | Close, Copy and Paste when a destination exists |
| Delivery or capture problem with text | Review header and a separate scrollable notice | Review and explicitly copy or paste |
| Failure without text | Error title and diagnostic | Close or Retry |
| Watcher disconnected | Reconnection message | Close |
| Idle or cancelled | No overlay or input region | None |

[TranscriptView.qml](../plugin/TranscriptView.qml) renders plain text. Its viewport fits up to four live lines or seven review lines, with a smaller budget on short screens. A scroll thumb shows the visible portion. The live view follows new words until the user scrolls up. Diagnostics open at the beginning. Mixed-direction text gets a separate trailing gutter for the three activity bars because a bidirectional cursor can sit between glyphs.

[VoiceHistory.qml](../plugin/VoiceHistory.qml) shows up to 32 recent samples. [VoiceMark.qml](../plugin/VoiceMark.qml) uses the input level for the microphone contour. Motion stops when the overlay is hidden. The reduced-motion setting disables decorative waves and the spinner rotation. Live levels still communicate sound. Keyboard activation has no entry or exit animation.

## Reproduce the visual checks

On Omarchy, use the offscreen renderer with a temporary output directory. These commands use generated text and never request the microphone or clipboard.

```sh
shots=$(mktemp -d)
plugin/tests/preview --gallery "$shots/default"
LANGUAGE_CODE=es CARD_WIDTH=320 plugin/tests/preview --gallery "$shots/narrow"
LANGUAGE_CODE=ar CARD_WIDTH=320 THEME=/usr/share/omarchy/themes/catppuccin-latte \
  plugin/tests/preview --gallery "$shots/rtl"
LANGUAGE_CODE=pt-BR BASE_SIZE=24 REDUCED=1 CARD_WIDTH=296 CARD_HEIGHT=400 \
  plugin/tests/preview --gallery "$shots/large"
```

[Gallery.qml](../plugin/tests/Gallery.qml) runs 26 scenarios through the same snapshot parser as the service, with a separate local frame for watcher disconnect. It records positions in logical pixels and checks action placement, overlap, available height and scroll direction. Use `plugin/tests/preview --check-layout` to discard the captures after testing. The [Wayland check](../plugin/tests/wayland) briefly shows a mock overlay on the actual desktop and checks focus and reconnection.

These checks complement physical microphone, hotplug, mixed-DPI and frame pacing tests. See [validation](validation.md).

## Design references

The original design used Telegram Android as a reference for the audio-reactive microphone and provisional text. The desktop implementation uses Quickshell and Omarchy controls. Emil Kowalski’s [design skills](https://github.com/emilkowalski/skills) informed the layout and interaction review.

- [VoiceLiveOverlay.java](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/VoiceLive/VoiceLiveOverlay.java): frosted transcript layer, typography, listening indicator, and lifecycle motion.
- [ChatActivityEnterView.java](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Components/ChatActivityEnterView.java): recording state integration and `RecordCircle`.
- [BlobDrawable.java](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Components/BlobDrawable.java): organic audio-reactive wave geometry.

# Upstream research and open decisions

## Primary references

- [Telegram Android](https://github.com/DrKLO/Telegram), particularly `TMessagesProj/src/main/java/org/telegram/ui/Dictation/`.
- [tinyasr](https://github.com/dkaraush/tinyasr): Zipformer-based local recognition and the proposed `en-es-it-pt` language pack.
- [tinylid](https://github.com/dkaraush/tinylid): Whisper-tiny-derived language identification.
- [Omarchy](https://github.com/basecamp/omarchy): current plugin, dictation, shell, and clipboard integration contracts.

## Implementation baseline

The installed target is Omarchy 4.6.1-1. The [v4.6.1 tag](https://github.com/basecamp/omarchy/tree/9cf54d3968224fa84cb3e8e8c326b62a0f6f4a6c) identifies the corresponding upstream release. We inspected the installed shell, service plugin API, [dictation bindings](https://github.com/basecamp/omarchy/blob/9cf54d3968224fa84cb3e8e8c326b62a0f6f4a6c/default/hypr/bindings/dictation.lua), backend adapter dispatch and [universal paste](https://github.com/basecamp/omarchy/blob/9cf54d3968224fa84cb3e8e8c326b62a0f6f4a6c/default/hypr/bindings/clipboard.lua). Other versions may differ.

See [engine and routing](engine.md) for the Telegram, tinyasr and tinylid revisions and source paths. The [model manifest](models.md) covers checksums, attribution and terms. The [service contract](architecture.md) describes local IPC and delivery.

## Established design choices

- Run recognition locally using tinyasr's native engine; ONNX conversion is unnecessary for the initial product.
- Include tinylid automatic language identification as a required component.
- Start with the four-language pack including Spanish.
- Display provisional output while speaking and refine it before final delivery.
- Treat a real Omarchy system as required validation infrastructure.

## Licensing diligence

The preceding investigation reported GPL-3.0-or-later for tinyasr/tinylid and GPL coverage of relevant model artifacts. Verify each component and artifact at the chosen revision before incorporating it. Preserve required notices and source availability obligations when distributing covered work. Converting a model format does not automatically remove its license conditions.

Earlier conversational statements about exactly when an entire application must be disclosed were overly broad: obligations depend on distribution, combination, and the applicable licenses. Do not use those statements as a legal conclusion for this project. Commercial use and private use are separate from distribution obligations. Private hosting of this repository does not grant additional rights over dependencies. Decide the project's license before shipping code or models.

## Open decisions

Supported versions beyond 4.6.1, distribution terms, broader speech evaluation and performance targets remain open. No commercial-license availability, upstream benchmark or feature parity is promised.

## Shortcut interaction

[Hex at 052ae25](https://github.com/anomalyco/hex/tree/052ae25d9447cf07989c53bf9e3c34b4c981383b) provided the reference for hold or toggle, delivery on stop and a compact [voice indicator](https://github.com/anomalyco/hex/blob/052ae25d9447cf07989c53bf9e3c34b4c981383b/src/dictation/indicator.rs). The Omarchy adapter uses the existing focus guard and the overlay expands to show the live transcript.

# Upstream research and open decisions

## Primary references

- [Telegram Android](https://github.com/DrKLO/Telegram), particularly `TMessagesProj/src/main/java/org/telegram/ui/Dictation/`.
- [tinyasr](https://github.com/dkaraush/tinyasr): Zipformer-based local recognition and the proposed `en-es-it-pt` language pack.
- [tinylid](https://github.com/dkaraush/tinylid): Whisper-tiny-derived language identification.
- [Omarchy](https://github.com/basecamp/omarchy): current plugin, dictation, shell, and clipboard integration contracts.

These references summarize the prior investigation. This documentation commit does not establish a fresh pinned upstream audit. Before implementation, record commit hashes, model checksums, and exact API/source references. Avoid relying on moving branch links for compatibility decisions.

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

- Supported Omarchy versions and exact plugin packaging API.
- Toggle and push-to-talk defaults without conflicts with existing bindings.
- Overlay layout, placement, and final-text confirmation behavior.
- Automatic paste versus explicit confirmation, including clipboard restoration behavior.
- Model distribution mechanism, reproducible builds, and update checks.
- Resource limits, first-run UX, and service autostart policy.

No commercial-license availability, upstream benchmark, or full feature parity is promised by this plan.

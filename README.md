# Omarchy Live Dictation

A planned local voice dictation plugin for Omarchy, inspired by Telegram Android: activate a shortcut, speak, and see an overlay update with the transcript in real time.

**Status: design only.** This repository contains the implementation plan and architecture. No working plugin, installation script, or verified desktop integration is included yet.

## Intended experience

1. Activate dictation with a configurable keyboard shortcut.
2. A small overlay appears without taking focus from the destination application.
3. Speak naturally; the transcript updates while speech recognition refines it.
4. Stop dictation to finalize the text. Paste into the previously focused application only when the configured behavior permits it; cancellation never pastes.

Automatic language detection is a core requirement. The proposed stack uses **tinylid**, based on the Whisper-tiny encoder, for language identification, and **tinyasr**, based on Zipformer2, for transcription. Whisper is not the transcription engine in this design.

The initial language pack is `en-es-it-pt`, with Spanish as the primary evaluation language. All recognition runs locally after model installation.

## Documentation

- [Product requirements](docs/requirements.md)
- [Architecture and language detection](docs/architecture.md)
- [Telegram-inspired overlay visual specification](docs/visual-design.md)
- [Implementation roadmap](docs/roadmap.md)
- [Validation strategy](docs/validation.md)
- [Upstream research and licensing considerations](docs/research.md)

## Development boundary

The initial development host is not an Omarchy desktop. Audio-file inference and protocol behavior can be tested there. Shortcut handling, microphone capture, overlay rendering, focus preservation, and paste behavior must be validated on a real Omarchy session before calling the plugin usable.

## Licensing status

The repository is private during planning. No project license has been selected yet. Upstream code and model licenses must be checked at pinned revisions before dependencies or artifacts are incorporated. Private repository visibility does not change upstream license obligations.

# Implementation roadmap

The original milestones below describe release criteria. The working preview now includes a Rust service, four-language inference, an Omarchy shell plugin and local setup. See [validation](validation.md) for measured results and the desktop checks still outstanding. Distribution remains an owner decision.

## 1. Pin upstream and inspect the target

Record tinyasr, tinylid, Telegram, and Omarchy revisions. Verify APIs, model formats, licenses, and the language-routing behavior. Inspect a connected Omarchy system before committing to shell integration. Select configuration paths, shortcut, first-run language, and final-text delivery policy.

Exit: reproducible dependency manifest and confirmed target contracts.

## 2. Build the headless recognition prototype

Load the ASR, VAD, and LID models. Feed real Spanish and English audio as paced chunks. Implement automatic language routing, capture replay, hypothesis replacement, finalization, and cancellation. Measure latency and memory on the development host.

Exit: real model inference with expected language decisions and intelligible final transcripts; publish precise test conditions.

## 3. Implement the service and control interface

Add the session lifecycle, bounded audio buffering, private IPC, snapshots, configuration, and guarded completion delivery. Exercise failures and stale result handling.

Exit: deterministic control and event behavior plus file-fed end-to-end inference.

## 4. Integrate with Omarchy

On the target desktop, add PipeWire microphone capture, shortcut bindings, and the live overlay. Verify focus preservation, monitor selection, final delivery, and cancellation using real interactions. Match the installed Omarchy version rather than assuming a specific shell API.

Implement the [Telegram-inspired visual specification](visual-design.md), including real audio-level feedback, coordinated entrance/exit motion, provisional text replacement, and blur/reduced-motion fallbacks. Validate frame pacing and focus on the target desktop.

Exit: a complete microphone → detected language → live overlay → finalized text flow on Omarchy.

## 5. Package and document

Provide installation, model setup, upgrade, troubleshooting, and uninstall instructions. Keep existing user settings recoverable and avoid silently replacing an existing dictation backend. Record target-system validation results and unresolved limitations.

Exit: reproducible installation and removal plus an explicitly scoped first release. Repository publication remains a separate owner decision.

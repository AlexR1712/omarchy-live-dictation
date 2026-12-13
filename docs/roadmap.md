# Roadmap

The current preview runs locally on Omarchy. The [README](../README.md) describes shipped behavior and [validation](validation.md) separates automated results from manual checks.

## Before a first release

- Complete the [release checklist](release.md), including corresponding source and upstream notices for binary downloads.
- Test installation, backend selection, upgrade and removal on a second Omarchy machine. Confirm that another selected dictation backend survives removal.
- Check the beginning and end of speech on a physical microphone, including AltGr layouts, and verify focus changes in a terminal and a GUI editor.
- Measure an hour of natural dictation. Check memory, CPU usage, time to final text and word continuity across decoder changes.

## Recognition quality

Evaluate same-speaker switches between Spanish and English at different pause lengths. Include accents, background noise, technical vocabulary and names. Compare missed or repeated words near window boundaries against a reference transcript. Keep evaluation audio outside Git and document permission to use it.

## Desktop integration

Test monitor hotplug, mixed scaling, lock and suspend. Investigate a reliable lock signal before introducing automatic cancellation. Until then, stop dictation before locking.

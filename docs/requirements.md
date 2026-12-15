# Product requirements

## Required behavior

- Integrate with Omarchy as a small plugin, following the currently installed version's plugin and dictation contracts.
- Provide configurable toggle activation and, where supported, push-to-talk.
- Show a compact overlay containing live text, recording/finalizing status, and detected language.
- Preserve keyboard focus so the user's destination application remains available.
- Support local automatic language detection through tinylid; a Spanish-only hardcoded path is insufficient.
- Use tinyasr streaming recognition and final refinement, preserving punctuation and capitalization.
- Stop live recording after 120 minutes and require manual review at the limit. Cancel active capture on lock, sleep or loss of the overlay. Rotate bounded audio windows and keep the full text available for delivery.
- Keep audio in memory only for the active capture and any replay required by language changes. Do not retain recordings by default.
- Distinguish provisional text from committed text; replace revisions instead of appending duplicate hypotheses.
- Provide explicit stop, cancel, busy, and error states.
- Never automatically paste cancelled or failed sessions. Offer recovered text for explicit review after a capture error.
- Support a manual language override and show errors when a required model is unavailable.

## Initial scope

Spanish-first evaluation with the English/Spanish/Italian/Portuguese model pack; one active session; one compact overlay on the active monitor; documented installation and removal. The preview offers Omarchy’s existing shortcuts as an opt-in backend. Shortcut sessions request guarded paste. Launcher sessions require explicit Copy or Paste.

## Deferred scope

Cloud recognition, AI rewriting, automatic translation, broad language-pack management, and continuous dictation across arbitrary language switches are outside the first milestone. Automatic detection of a session's language remains required; that alone is not a promise of word-level code-switching support.

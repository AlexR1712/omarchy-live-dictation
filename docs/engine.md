# Recognition and language routing

The recognition worker accepts signed 16-bit mono PCM at 16 kHz. It verifies the uncompressed model bytes against [models.sha256](../models.sha256) before parsing. Manual mode fixes one language for the session and only needs the ASR and VAD files. Automatic mode also requires the language model.

## Streaming and replay

[tinyasr at 70ba462](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/src/lib.rs) loads the four-language Zipformer2 recognizer and Silero VAD. Its [Session](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/src/session.rs) borrows those models. Each partial replaces the previous provisional suffix. Commits advance a byte boundary in the assembled UTF-8 string. We preserve punctuation, capitalization and word join flags. Stopping calls Session::finish and returns only committed text.

Auto starts each phrase with all four languages enabled. The last confirmed language is a hint to the provisional stream. The mode remains Auto throughout. After tinylid confirms a language, the engine replays only the active phrase in that language. Manual selections stay fixed.

A pause of 640 ms or longer after at least 250 ms of speech finishes the phrase. The engine retains that text, resets detection and starts a fresh decoder for the next phrase. A shorter gap of at least 128 ms after one second of speech is a possible switch. The detector checks the following 1.5 seconds of voiced audio and can retry after two seconds. A confident switch splits at the middle of the original gap. The recognizer refines the earlier part in its original language and replays the later part separately. This heuristic does not guarantee recognition of individual foreign words or seamless switches without a pause.

## Long recordings

The service limits live capture to 120 minutes. Offline files can run longer. The recognition worker rotates its decoder and replay buffer independently of the recorder. In Auto, after 20 seconds of buffered audio, a gap of 160 ms is enough for a fresh window. This also releases old silence. In either mode, a window that reaches 30 seconds is finalized internally. A rollover never stops PipeWire, changes the session ID or triggers paste.

When speech crosses that edge, the worker uses the start time of the first independent word in the last two seconds and its UTF-8 byte offset. It freezes the preceding text and replays the remaining audio in the next window. If there is no suitable word, it retains up to two seconds after the last committed word. Timestamps are estimates, so a forced boundary can still affect spelling, punctuation or capitalization.

At 16 kHz, 30 seconds of float samples occupy 1.92 MB. Auto keeps a second buffer for voiced samples. Allow for chunk alignment, vector capacity, recognizer internals, models and temporary inference buffers. The worker sends newly frozen text once per boundary and revises only the active suffix. The controller keeps the complete document in RAM for delivery. Its size grows with the text. Watchers receive a bounded preview as described in the [service protocol](architecture.md).

## Automatic mode

We checked the routing rules against Telegram Android revision 4a0740d. The relevant sources are [DictationLid](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Dictation/DictationLid.java), [DictationRecognizer](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Dictation/DictationRecognizer.java) and [DictationAsr](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Dictation/DictationAsr.java).

| Speech collected | Minimum probability to confirm |
| --- | --- |
| 1 second | 85% |
| 2 seconds | 75% |
| 5 seconds | 60% |
| 10 seconds | 50% |

At these checkpoints, [tinylid at 64739ce](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/src/lib.rs) predicts in fast mode. Its restrict method redistributes unsupported languages' probability mass to related allowed languages or the other class. A scheduled correction within a phrase needs at least 80%. A short-gap switch needs 85% initially or 75% with two seconds of evidence. It can misclassify mixed speech, related languages or very short clips.

Our timing uses [Silero VAD](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/src/vad.rs) on 512-sample frames with a 0.5 threshold and up to 128 ms of preceding audio per onset. Telegram uses a noise-floor estimate. An unconfirmed route also gets a check after half a second of silence if at least one second of speech has accumulated and at least half a second is new.

At a phrase boundary or stop, an unconfirmed route with at least half a second of speech gets one last verdict. We cap the required probability at 60%. If the detector scores `other` at 60% or above, we finish the running decoder as [Telegram does for active recognition](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Dictation/DictationRecognizer.java#L330-L364). This preserves earlier text and lets the next phrase start fresh. The language stays unconfirmed for that fragment.

For other inconclusive verdicts, tinyasr can compare supported languages scoring at least 10% each. A comparison does not count as confirmed language detection. Below half a second or without qualifying candidates the provisional route remains in use.

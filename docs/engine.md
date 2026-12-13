# Recognition and language routing

The recognition worker accepts signed 16-bit mono PCM at 16 kHz. It verifies the uncompressed model bytes against [models.sha256](../models.sha256) before parsing. Manual mode fixes one language for the session and only needs the ASR and VAD files. Automatic mode also requires the language model.

## Streaming and replay

[tinyasr at 70ba462](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/src/lib.rs) loads the four-language Zipformer2 recognizer and Silero VAD. Its [Session](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/src/session.rs) borrows those models. Each partial replaces the previous provisional suffix. Commits advance a byte boundary in the assembled UTF-8 string. We preserve punctuation, capitalization and word join flags. Stopping calls Session::finish and returns only committed text.

One worker serializes a session's decisions. If the route changes, it drops the previous decoder and transcript, starts a new session with the same models and replays all buffered samples, including silence. Only the resulting snapshot goes to the caller. Even a previously committed sentence may change during a replay.

The engine enforces a two-minute limit, or 1,920,000 samples. Automatic mode keeps up to 7.68 MB of normalized PCM for replay plus approximately 30 seconds of speech for language identification. This excludes model memory, decoder state, allocator overhead and temporary inference buffers. After the ten-second check confirms a language the replay buffer is released. Dropping the engine releases all session state.

## Automatic mode

We checked the routing rules against Telegram Android revision 4a0740d. The relevant sources are [DictationLid](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Dictation/DictationLid.java), [DictationRecognizer](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Dictation/DictationRecognizer.java) and [DictationAsr](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Dictation/DictationAsr.java).

| Speech collected | Minimum probability to confirm |
| --- | --- |
| 1 second | 85% |
| 2 seconds | 75% |
| 5 seconds | 60% |
| 10 seconds | 50% |

At these checkpoints, [tinylid at 64739ce](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/src/lib.rs) predicts in fast mode. Its restrict method redistributes unsupported languages' probability mass to related allowed languages or the other class. Changing an already confirmed language requires at least 80%. This is whole-session detection. It can misclassify mixed speech, related languages or very short clips.

Our timing uses [Silero VAD](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/src/vad.rs) on 512-sample frames with a 0.5 threshold and up to 128 ms of preceding audio per onset. Telegram uses a noise-floor estimate. An unconfirmed route also gets a check after half a second of silence if at least one second of speech has accumulated and at least half a second is new.

At stop, an unconfirmed route with at least half a second of speech gets one last verdict. We cap the required probability at 60%. If the other class scores at least 60% we report an error and suggest manual mode. Otherwise, when confidence is insufficient, tinyasr can compare supported languages scoring at least 10% each. A comparison does not count as confirmed language detection. Below half a second or without qualifying candidates the provisional route remains in use.

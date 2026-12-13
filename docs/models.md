# Model setup and audio fixtures

Run these commands from the repository. Setup needs Bash, GNU coreutils, gzip and curl.

```sh
scripts/models
scripts/models --check
```

Setup downloads about 36 MiB from GitHub and installs about 42 MiB under
`${XDG_DATA_HOME:-$HOME/.local/share}/live-dictation/models`. Set
`LIVE_DICTATION_MODELS` to override this directory in both setup and the
recognizer. Use a dedicated directory. Setup owns `asr.bin`, `vad.bin` and
`lid.bin` there. To remove the models, delete these three files.

`--check` verifies local files offline. A normal run also stays offline when
all checksums match. Otherwise, [scripts/models](../scripts/models) fetches
the pinned archives and checks their SHA-256 hashes before decompression.
It validates the entire staged set against [models.sha256](../models.sha256)
before replacing each file by rename. Rerun setup if interrupted. The
[offline tests](../tests/models.sh) exercise failed checks, cleanup, repair
and repeated setup using small synthetic files.

## Sources and notices

| Installed file | Pinned upstream artifact | Unpacked bytes |
| --- | --- | ---: |
| `asr.bin` | [tinyasr · en-es-it-pt.tzf.gz](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/models/en-es-it-pt.tzf.gz) | 36,923,569 |
| `vad.bin` | [tinyasr · silero_vad.onnx.gz](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/models/silero_vad.onnx.gz) | 2,204,103 |
| `lid.bin` | [tinylid · tinylid.bin.gz](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/tinylid.bin.gz) | 4,438,743 |

- [tinyasr's license statement](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/README.md#license) explicitly includes the models directory under GPL-3.0-or-later. It credits ESPnet's [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) training data and Silero VAD.
- The unpacked VAD hash matches [Silero's upstream ONNX file](https://github.com/snakers4/silero-vad/blob/57053ec6ef95ab4704d380e3ff5b98c2f093586c/src/silero_vad/data/silero_vad.onnx). Copyright © 2020-present Silero Team. See the [MIT license and notice](https://github.com/snakers4/silero-vad/blob/57053ec6ef95ab4704d380e3ff5b98c2f093586c/LICENSE).
- [tinylid's crate manifest](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/Cargo.toml) specifies GPL-3.0-or-later. The pinned repository contains a [GPLv3 license](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/LICENSE) and no separate statement about its weights. Confirm model terms before redistribution.

No model files are checked into this repository. Before distributing a build, review the project license, source availability and third-party notices for both the linked Rust libraries and any models to be shipped.

## Reproduce the four speech checks

[scripts/samples](../scripts/samples) optionally downloads four real read-speech
recordings from Google's [FLEURS dataset](https://huggingface.co/datasets/google/fleurs/tree/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data)
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), Conneau et al.,
[FLEURS](https://arxiv.org/abs/2205.12446)). It checks the first 2 MiB of each
development archive by SHA-256, extracts one member with GNU tar, then uses
FFmpeg to convert to 16 kHz mono signed 16-bit PCM WAV without metadata.
Use an empty output directory.

```sh
samples=$(mktemp -d)
scripts/samples "$samples"
for language in es en it pt; do
    target/release/live-dictation transcribe "$samples/$language.wav" --json
done
```

| Output | Split and reference | Original recording | Duration |
| --- | --- | --- | ---: |
| `es.wav` | [es_419 dev, ID 1615](https://huggingface.co/datasets/google/fleurs/blob/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data/es_419/dev.tsv) | `10027710469591428283.wav` | 8.40 s |
| `en.wav` | [en_us dev, ID 1548](https://huggingface.co/datasets/google/fleurs/blob/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data/en_us/dev.tsv) | `10010138729160973689.wav` | 6.54 s |
| `it.wav` | [it_it dev, ID 1618](https://huggingface.co/datasets/google/fleurs/blob/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data/it_it/dev.tsv) | `10017639081645832204.wav` | 15.84 s |
| `pt.wav` | [pt_br dev, ID 1565](https://huggingface.co/datasets/google/fleurs/blob/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data/pt_br/dev.tsv) | `10021311324523185658.wav` | 11.82 s |

These clips exercise language detection and transcription. They are too few
for an accuracy estimate and do not exercise microphone capture.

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

[scripts/sources](../scripts/sources) fetches the Rust code for
[tinyasr](https://github.com/dkaraush/tinyasr/tree/70ba462fabf7683f1da0252f8223a94396aca4f6)
and [tinylid](https://github.com/dkaraush/tinylid/tree/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f)
at the same commits as the downloads below. Both crates declare
`GPL-3.0-or-later`. The executable links both crates. The weights are
separate files loaded at runtime. Neither the downloaded sources nor
the weights are tracked here.

| Installed file | Pinned upstream artifact | Unpacked bytes |
| --- | --- | ---: |
| `asr.bin` | [tinyasr · en-es-it-pt.tzf.gz](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/models/en-es-it-pt.tzf.gz) | 36,923,569 |
| `vad.bin` | [tinyasr · silero_vad.onnx.gz](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/models/silero_vad.onnx.gz) | 2,204,103 |
| `lid.bin` | [tinylid · tinylid.bin.gz](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/tinylid.bin.gz) | 4,438,743 |

- [tinyasr's license statement](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/README.md#license) explicitly includes the models directory under GPL-3.0-or-later. It credits ESPnet's [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) training data and Silero VAD.
- The unpacked VAD hash matches [Silero's upstream ONNX file](https://github.com/snakers4/silero-vad/blob/57053ec6ef95ab4704d380e3ff5b98c2f093586c/src/silero_vad/data/silero_vad.onnx). Copyright © 2020-present Silero Team. See the [MIT license and notice](https://github.com/snakers4/silero-vad/blob/57053ec6ef95ab4704d380e3ff5b98c2f093586c/LICENSE).
- [tinylid's crate manifest](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/Cargo.toml) specifies GPL-3.0-or-later. Its [README](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/README.md) describes a fine-tuned, quantized Whisper-tiny encoder. The [original Whisper weights](https://github.com/openai/whisper#license) carry [OpenAI's MIT notice](https://github.com/openai/whisper/blob/main/LICENSE). The pinned tinylid repository contains a [GPLv3 license](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/LICENSE) and no separate statement about its weights. Confirm the terms for the derived file before redistribution and preserve upstream notices.

## Checking a release

Use a fresh checkout. [Cargo.lock](../Cargo.lock) pins registry dependencies,
but the two local path dependencies rely on the commits in `scripts/sources`.
The manifests in `crates/` point to the downloaded Rust files. Setup checks
the manifests against upstream and checks the SHA-256 digest of each unpacked
source tree when using a release archive without Git metadata.
The following commands show the actual revisions and the declared terms
of each package resolved for a native build. For a cross-build, substitute
the target triple for `$host`.

```sh
scripts/sources
for repo in .deps/tinyasr .deps/tinylid; do
    git -C "$repo" rev-parse HEAD
    git -C "$repo" status --porcelain --untracked-files=all
done
host=$(rustc -vV | sed -n 's/^host: //p')
cargo metadata --locked --format-version 1 --filter-platform "$host" |
    jq -r '.packages[] | [.name, .version, (.license // .license_file // "unspecified")] | @tsv' |
    sort
```

Expect each revision to match the script and each status to be empty.
Record the compiler version with `rustc -Vv`. A lockfile alone does not
pin the compiler, system tools or desktop.

- **Source release.** Include the [project license](../LICENSE) and
  [third-party notices](../THIRD-PARTY-NOTICES.txt). Keep model
  files, Git metadata and downloaded recordings out of the source archive.
- **Binary release.** Check [GPLv3 sections 1 and 4–6](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/LICENSE)
  for the release method. Prepare the corresponding source, including the
  matching dependency sources and build and installation scripts. Collect
  the applicable licenses and copyright notices from the actual packages.
  The metadata listing is only an inventory. For example, the locked
  `unicode-ident` crate declares an additional `Unicode-3.0` term.
- **Model changes.** Check upstream notices again when changing revisions.
  Update the source and archive pins together, verify both compressed and
  unpacked hashes, rebuild the executable with the new manifest and rerun
  the [speech checks](validation.md).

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

The [dataset card](https://huggingface.co/datasets/google/fleurs/blob/70bb2e84b976b7e960aa89f1c648e09c59f894dd/README.md)
credits Alexis Conneau, Min Ma, Simran Khanuja, Yu Zhang, Vera Axelrod,
Siddharth Dalmia, Jason Riesa, Clara Rivera and Ankur Bapna (2022).
The [service tests](../tests/service.py) check short excerpts of the
transcripts. Some tests trim, pad or concatenate recordings in temporary
directories. When sharing a sample or excerpt, include the dataset credit,
the source and recording ID above, the [CC BY 4.0 license](https://creativecommons.org/licenses/by/4.0/)
and a description of any changes. See [section 3](https://creativecommons.org/licenses/by/4.0/legalcode.en#s3)
for the attribution terms.

These clips exercise language detection and transcription. They are too few
for an accuracy estimate and do not exercise microphone capture.

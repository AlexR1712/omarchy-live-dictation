# Licensing and attribution

The [GNU GPL version 3 or later](../LICENSE) covers the original Rust service, Quickshell plugin, translations, scripts, tests and written documentation. Copyright © 2026 Live Dictation contributors. The SPDX identifier is `GPL-3.0-or-later`. You may run the software for any purpose, including commercial use. When sharing modified versions, preserve the notices, identify your changes and dates, and distribute the covered work under the GPL. See the [release checklist](release.md#binary-or-model-distribution) for binary downloads.

## Rust dependencies

The executable links [tinyasr](https://github.com/dkaraush/tinyasr/blob/70ba462fabf7683f1da0252f8223a94396aca4f6/Cargo.toml) and [tinylid](https://github.com/dkaraush/tinylid/blob/64739ceb84a49d2b57bf2b017ac5a70cb6659a4f/Cargo.toml). Both declare `GPL-3.0-or-later`. Using the same terms for Live Dictation lets recipients modify and redistribute the combined program under one license.

The [notices](../THIRD-PARTY-NOTICES.txt) cover both pinned libraries and all 50 registry packages in the reviewed [lockfile](../Cargo.lock), including build tools and target-specific packages. Each registry package offers MIT terms. We use that option, including for the older `MIT/Apache-2.0` declaration in `version_check`. The [Unicode license](https://www.unicode.org/license.txt) also applies to `unicode-ident`. Run `live-dictation license` to read the embedded texts without connecting to the service.

After changing dependencies, review their license files and source headers, including any additional credits. Update [scripts/notices](../scripts/notices) for new terms or source notices, then compare the regenerated inventory with the committed one. Cargo may download crates for other targets.

```sh
scripts/notices | diff -u THIRD-PARTY-NOTICES.txt -
```

Cargo metadata excludes the toolchain. For the Rust standard library, review the actual compiler distribution's `share/doc/rust/COPYRIGHT-library.html` and `licenses/` under `rustc --print sysroot`. Record the compiler version for each release.

## Models, recordings and desktop tools

- The [model table](models.md#sources-and-notices) identifies the four-language ASR weights, Silero VAD and the Whisper-derived language detector. Setup fetches these separately. Keep the original model notices and verify redistribution rights for each file before bundling weights.
- [FLEURS recordings and transcript excerpts](models.md#reproduce-the-four-speech-checks) have their own CC BY 4.0 attribution and modification requirements. The audio fixtures are optional downloads.
- The plugin imports Omarchy shell components, Quickshell and Qt Quick from the host. The reviewed Omarchy 4.6.1 environment packages Omarchy under MIT, Quickshell under LGPL-3.0-only and Qt Declarative with LGPLv3, GPLv3 and commercial options.
- PipeWire, Hyprland, wl-clipboard, systemd, FFmpeg and the [installation tools](../README.md#install) run as external programs. The desktop ZIP includes none of these packages or the desktop runtime. Check their specific builds and terms if repackaging them.
- [Telegram Android, Hex and Omarchy](research.md) are implementation and interaction references. The [overlay design notes](visual-design.md#design-references) give additional credits. Upstream projects retain their own licenses.

## Presentation media

The software license does not grant reuse rights to the demo video, poster, screenshots or social preview. Third-party rights remain with their respective holders.

The [demo](../README.md#demo) uses a programmatically drawn lake scene, original synthesized music and a scripted rendering of the plugin. Speech was synthesized locally with [Kokoro-82M v1.0 ONNX](https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/tree/1939ad2a8e416c0acfeecc08a694d14ef25f2231) (Apache-2.0), blending `af_heart` and `ef_dora`. Titles use Adwaita Sans and Adwaita Mono (SIL Open Font License 1.1). Cap and FFmpeg were production tools. The social preview is an AI-generated illustration based on the demo poster. The repository includes no voice models or font files.

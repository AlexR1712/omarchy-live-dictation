# Release checklist

Local verification can be completed without changing repository visibility. Publication and packaging are separate owner decisions.

## Source review

- [x] Adopt [GPL-3.0-or-later](../LICENSE) for the original software and written documentation. Record it in Cargo metadata and the README and document [third-party terms](licensing.md).
- [ ] Check the [notices](licensing.md#rust-dependencies) against the release lockfile and pinned revisions. Recheck model terms and media permissions before including any assets. Keep Cargo publishing disabled unless a crate release is intended.
- [ ] Inspect the full branch history, including author and committer addresses, screenshots and deleted files. Check the release tree for credentials, private paths, recordings, transcripts, weights, build outputs and dependency checkouts.
- [ ] Check that public issue templates avoid asking people to post speech or unredacted service logs. Identify a private contact method for security reports.
- [ ] Inspect the exact candidate commit and any other branches or tags visible on the remote before changing visibility. Local ignore rules cannot remove data already committed.

Useful read-only checks from the checkout include

```sh
git status --short --branch
git log --format='%h %an <%ae> %cn <%ce>' HEAD
git rev-list --objects HEAD
git archive --format=tar HEAD | tar -tf -
```

## Functional review

- [ ] Run the [isolated tests](../CONTRIBUTING.md) in a clean checkout, including the four speech samples. Confirm CI and review warnings.
- [ ] On a supported Omarchy session, verify the launcher, both shortcuts, manual review, cancellation, a long recording and focus changes. Use disposable, non-sensitive text.
- [ ] Test an upgrade and both removal choices in an isolated account. Verify the previous backend is restored and custom model locations remain untouched.
- [ ] Update [validation](validation.md) with versions, test conditions and known limitations. Check the [installation guide](../README.md#install), commands and English screenshot against the same build.

## Binary or model distribution

For a downloadable executable, provide equivalent access to its complete corresponding source at no additional charge alongside the binary. Follow [GPLv3 §§1 and 4–6](../LICENSE). Include the exact project tree, pinned library and registry sources, build and installation scripts, lockfile, notices and build instructions. Preserve any required change notices. Test the source bundle in a clean directory. GitHub's automatic source archive omits the dependency checkouts.

Run the packaged `live-dictation license` and verify the GPL and [Cargo notices](../THIRD-PARTY-NOTICES.txt). Review the actual toolchain's standard library notices and include applicable additional notices with the release. Keep model weights and fixtures separate. See [model terms](models.md#sources-and-notices) before considering redistribution.

## Signed desktop updates

Use a clean checkout on the target Omarchy architecture. Bump the version in Cargo.toml, Cargo.lock and plugin/manifest.json together. Run the fixture suite and `tests/desktop`. Use a dedicated Ed25519 signing key stored outside the repository. Only the public key belongs in `share/release-signers`. Keep a secure backup of the private key. For a planned rotation, distribute the new public key in a release signed by the old key before switching signers.

```sh
scripts/package /path/to/private/release-key
```

This builds with the locked Rust dependencies, packages the executable, helper scripts, desktop files, systemd units, model checksums, public key and runtime plugin, then signs and verifies the ZIP locally. It does not upload anything. Review the files under `target/` and the distribution checklist above before publishing. For a stable GitHub Release tagged `vX.Y.Z`, attach both `live-dictation-vX.Y.Z-linux-ARCH.zip` and its matching `.zip.sig` for each supported architecture. Use the architecture reported by `uname -m`. The full ZIP filename is the OpenSSH signature namespace.

The updater compares stable numeric versions from the most recent 100 releases, skips drafts and prereleases, and requires the expected binary and plugin versions. A changed model checksum manifest requires an explicit source upgrade. The updater locks the installation, stages verified files, blocks new recordings during activation and checks service readiness. File replacement uses per-file atomic renames. Rollback handles installation and activation errors. After an interrupted machine shutdown, rerun the source installer to repair an incomplete installation.

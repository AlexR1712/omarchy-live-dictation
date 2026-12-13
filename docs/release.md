# Release checklist

Local verification can be completed without changing repository visibility. Publication and packaging are separate owner decisions.

## Source review

- [ ] Choose a project license. Add its text, update Cargo metadata and README, and review [dependency and model terms](models.md#sources-and-notices). Keep Cargo publishing disabled unless a crate release is intended.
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
- [ ] Update [validation](validation.md) with versions, test conditions and known limitations. Check the screenshot, English instructions and [Spanish guide](es.md) against the same build.

## Binary or model distribution

Review the exact component versions and [release materials](models.md) separately for any packaged build. Keep the matching source, checksums, notices and installation instructions together. Resolve the terms for each model before bundling weights. The source checkout uses a separate model downloader.

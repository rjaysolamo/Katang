# Release Checklist

## Before release

- [ ] Confirm the release scope and target version.
- [ ] Review all changes since the previous release.
- [ ] Check for unintended public API or MSRV changes.
- [ ] Update workspace and crate version references where required.
- [ ] Update changelog and user-facing documentation.
- [ ] Check license, README, and package metadata.
- [ ] Review dependency changes and lockfile updates.
- [ ] Confirm no secrets, local configuration, or generated build artifacts are included.

## Validation

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo check --workspace --locked`
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings`
- [ ] `cargo test --workspace --locked`
- [ ] `cargo test --workspace --doc`
- [ ] `cargo doc --workspace --no-deps`
- [ ] `cargo audit`
- [ ] `cargo deny check`
- [ ] `cargo machete`
- [ ] Review examples and platform-specific validation relevant to the release, including the WebAssembly target where applicable.
- [ ] Inspect package contents before any registry publication.

## Publish

- [ ] Review and approve the generated release-plz pull request, including exact crate versions and changelogs.
- [ ] In Repository Settings → Actions → General, enable “Allow GitHub Actions to create and approve pull requests”; confirm the release job has `contents: write` and `pull-requests: write`.
- [ ] Confirm crates.io Trusted Publishing setup for every eligible crate.
- [ ] Confirm any never-before-published crate has completed its one-time manual bootstrap publish.
- [ ] Merge the approved release pull request to trigger the main-branch publication workflow.
- [ ] Verify the Publish crates.io workflow and per-crate publication results.
- [ ] Create a version tag only when an owner explicitly intends to run the separate tag-validation workflow.
- [ ] Record known limitations and verify the published crate pages and installation instructions.

## After release

- [ ] Confirm installation or download instructions.
- [ ] Check CI and release artifacts.
- [ ] Record follow-up issues for deferred work.

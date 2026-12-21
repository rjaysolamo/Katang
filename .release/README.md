# Katang Release Process

This directory contains the human-reviewed release procedure and checklist. The repository uses `release-plz` to prepare version/changelog pull requests and publish eligible crates after the corresponding release PR is merged. The separate tag-triggered workflow validates a tagged source revision; it does not publish crates or upload compiled binaries.

## Versioning

Katang uses the workspace version in the root `Cargo.toml`. Keep crate versions aligned unless a deliberate workspace policy change is reviewed.

Follow Semantic Versioning:

- **Patch:** backwards-compatible fixes.
- **Minor:** backwards-compatible functionality.
- **Major:** breaking public API changes.
- **Pre-release:** use explicit identifiers such as `0.1.0-alpha.1` while APIs are experimental.

Because Katang is in early development, clearly label pre-release artifacts and document API instability. A pushed version tag must match the workspace version (for example, workspace version `0.1.0-alpha.1` requires tag `v0.1.0-alpha.1`).

## Automated crates.io release flow

The `.github/workflows/publish-crates.yml` workflow runs on pushes to `main` and first calls the shared CI workflow. If CI succeeds, it runs two independent `release-plz` operations:

1. **Prepare next crate releases:** create or update a release pull request with the eligible workspace version and changelog changes. Review this PR like any other public API/version change; do not auto-merge it without checking the generated diff.
2. **Publish eligible workspace crates:** publish versions that are eligible and not yet present on crates.io. The release configuration disables unconditional releases, so an unchanged crate should not be force-released on every push.

Merging a release PR is an explicit maintainer approval of its proposed versions and changelogs. That merge then triggers the normal main-branch workflow; publication still depends on all required CI jobs succeeding.

### One-time repository and registry setup

Before relying on automated publishing, an owner must verify all of the following in the GitHub and crates.io settings:

- In **Repository Settings → Actions → General → Workflow permissions**, enable **Allow GitHub Actions to create and approve pull requests**. This repository-level toggle is separate from the YAML `permissions:` block; the `release-pr` job also needs `contents: write` and `pull-requests: write`. If the setting is disabled, GitHub rejects release-plz PR creation with HTTP 403 even when the workflow requests the correct job permissions. If the repository inherits a restrictive organization policy, an organization owner must allow it.
- Keep the called CI workflow read-only; grant write permissions only to the release jobs that need them.
- The crates.io Trusted Publishing configuration is set up for this exact GitHub repository and publishing workflow for every crate that has completed its first manual publication.
- Any crate that has never been published is bootstrapped with a one-time manual publish by an authorized owner before Trusted Publishing can take over.
- The workflow has the OIDC `id-token: write` permission required by Trusted Publishing.
- Crate ownership, package metadata, dependency order, and the exact eligible versions have been reviewed.

These repository/registry settings cannot be verified from source files alone. A successful Rust CI run does not prove that OIDC trust, GitHub Actions repository permissions, or crates.io crate ownership are configured correctly.

## Release preparation

1. Review changes since the previous release and determine whether a release is intended.
2. Review the release-plz PR and confirm version increments, dependency ordering, generated changelogs, and workspace version alignment.
3. Check public API and MSRV compatibility, package metadata, licenses, README files, and included package contents.
4. Run the full validation checklist in `CHECKLIST.md`.
5. Merge the release PR only after the generated release diff is approved.
6. Verify the subsequent `Publish crates.io` workflow and inspect its per-crate publication results.
7. Verify the published crate pages and installation instructions. Record any crates skipped because first-publication bootstrap or Trusted Publishing setup remains outstanding.

Do not manually create a release tag or run `cargo publish` as a substitute for the automated flow unless an owner has intentionally chosen a documented manual recovery procedure. Never store registry tokens in the repository.

## Tag validation and release assets

The `.github/workflows/release.yml` workflow validates a tag against the workspace version and runs locked formatting, Clippy, tests, workspace checks, and package validation. It does not create a GitHub Release, upload compiled binaries, or publish crates.

Katang is currently a Rust library workspace without a dedicated binary distribution. GitHub provides source archives for tags. Add compiled assets only when a supported distributable target exists and its build, naming, checksums, and platform support can be tested in CI.

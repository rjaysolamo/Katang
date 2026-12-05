# Katang Release Process

This directory contains the human-reviewed release procedure and checklist. The GitHub release workflow validates tagged source revisions; it does not publish crates or upload compiled binaries.

## Versioning

Katang uses the workspace version in the root `Cargo.toml`. Keep crate versions aligned unless a deliberate workspace policy change is reviewed.

Follow Semantic Versioning:

- **Patch:** backwards-compatible fixes.
- **Minor:** backwards-compatible functionality.
- **Major:** breaking public API changes.
- **Pre-release:** use explicit identifiers such as `0.1.0-alpha.1` while APIs are experimental.

Because Katang is in early development, clearly label pre-release artifacts and document API instability. A pushed version tag must match the workspace version (for example, workspace version `0.1.0-alpha.1` requires tag `v0.1.0-alpha.1`).

## Release preparation

1. Review merged changes since the previous release.
2. Confirm the intended version and compatibility impact.
3. Update the workspace version and any version references that must remain synchronized.
4. Review README, architecture docs, changelog, and crate metadata.
5. Run the full validation checklist in `CHECKLIST.md`.
6. Inspect the final diff and commit the release preparation.
7. Create an annotated version tag matching the workspace version.
8. Push the tag to run the release validation workflow.
9. Publish release notes that describe changes, breaking changes, known limitations, and validation.
10. Verify the GitHub release after publication.

Do not publish or tag a release until the repository owner has reviewed the exact commit and version.

## Release assets

Katang is currently a Rust library workspace with no dedicated binary or WASM distribution crate. GitHub automatically provides source archives for tags. The release workflow validates all workspace crates and their package contents, but does not upload compiled release assets.

Add compiled assets only when a supported distributable target exists and its build, naming, checksums, and platform support can be tested in CI.

## Cargo publishing

Publishing crates to crates.io is a separate, explicit operation. Confirm crate metadata, dependency order, package contents, ownership, and registry credentials before running `cargo publish`. Never store registry tokens in the repository.

Trusted publishing and crate ownership must be configured before adding an automated crates.io publish job.

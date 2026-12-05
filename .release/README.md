# Katang Release Process

This directory contains the human-reviewed release procedure and checklist. It does not itself publish packages or create GitHub releases.

## Versioning

Katang uses the workspace version in the root `Cargo.toml`. Keep crate versions aligned unless a deliberate workspace policy change is reviewed.

Follow Semantic Versioning:

- **Patch:** backwards-compatible fixes.
- **Minor:** backwards-compatible functionality.
- **Major:** breaking public API changes.
- **Pre-release:** use explicit identifiers such as `0.1.0-alpha.1` while APIs are experimental.

Because Katang is in early development, clearly label pre-release artifacts and document API instability.

## Release preparation

1. Review merged changes since the previous release.
2. Confirm the intended version and compatibility impact.
3. Update the workspace version and any version references that must remain synchronized.
4. Review README, architecture docs, changelog, and crate metadata.
5. Run the full validation checklist in `CHECKLIST.md`.
6. Inspect the final diff and commit the release preparation.
7. Create an annotated Git tag matching the version, for example `v0.1.0-alpha.1`.
8. Publish release notes that describe changes, breaking changes, known limitations, and validation.
9. Verify the published release and artifacts after publication.

Do not publish or tag a release until the repository owner has reviewed the exact commit and version.

## Cargo publishing

Publishing crates to crates.io is a separate, explicit operation. Confirm crate metadata, dependency order, package contents, ownership, and registry credentials before running `cargo publish`. Never store registry tokens in the repository.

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
- [ ] Review examples and platform-specific validation relevant to the release.
- [ ] Inspect package contents before any registry publication.

## Publish

- [ ] Review and approve the exact release commit.
- [ ] Create an annotated version tag.
- [ ] Publish release notes with known limitations.
- [ ] Publish crates only when explicitly intended and approved.
- [ ] Verify the GitHub release and any published artifacts.

## After release

- [ ] Confirm installation or download instructions.
- [ ] Check CI and release artifacts.
- [ ] Record follow-up issues for deferred work.

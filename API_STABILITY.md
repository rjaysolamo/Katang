# API stability and compatibility policy

KATANG is currently version `0.1.3`. Its public APIs are experimental and may change before the first stable `1.0.0` release. A successful build or a published `0.x` crate does not imply a stable API guarantee.

This policy defines how compatibility changes are reviewed and communicated. It does not promise that every pre-1.0 change is backwards-compatible.

## Before 1.0.0

While the workspace major version is `0`:

- **Patch releases (`0.y.z` to `0.y.(z+1)`)** should contain backwards-compatible bug fixes, documentation corrections, and internal changes. Do not remove or change a documented public API in a patch release.
- **Minor releases (`0.y.z` to `0.(y+1).0`)** may introduce new functionality and may contain reviewed breaking API changes. Breaking changes must be called out in release notes with migration guidance.
- **Unreleased changes** may evolve public APIs, but pull requests must identify any compatibility impact and update examples, crate docs, and tests.
- Do not claim a pre-1.0 API is stable merely because it has been present for multiple releases.

The project will not use patch releases to make intentional public API breaks. If an urgent security or correctness issue requires a compatibility break, document the reason, migration path, and explicit versioning decision in the release PR.

## After 1.0.0

Once a crate is declared stable at `1.0.0`, follow Semantic Versioning:

- **Patch:** backwards-compatible bug fixes and documentation changes.
- **Minor:** backwards-compatible functionality.
- **Major:** backwards-incompatible public API or behavior changes.

A stable API includes documented public types, functions, methods, trait contracts, error variants, and behavior explicitly promised by crate documentation. Platform-specific capabilities are stable only when the relevant crate documentation says they are supported; host or hardware assumptions must not be inferred from shared APIs.

## Deprecation

For stable APIs:

1. Prefer adding a replacement API before removing an existing one.
2. Mark the old item with Rust's `#[deprecated]` attribute and provide a concise migration note.
3. Keep the deprecated API available for at least one minor release cycle where practical.
4. Remove it only in a major release, with the migration documented in release notes.

A deprecation period may be shortened only for security, soundness, or serious correctness issues. Explain the exception in the release notes.

Before 1.0, deprecation may be used to guide users toward a replacement, but it is not a promise of a fixed support window. Any removal or replacement still requires an explicit compatibility note in the release PR.

## What counts as a breaking change

Review a change as potentially breaking when it:

- Removes, renames, or changes the signature or visibility of a documented public item.
- Adds a required field to a public struct that downstream users construct directly.
- Adds a required trait method or changes trait bounds in a way that breaks implementations.
- Changes a documented error, validation, timing, interpolation, ordering, or lifecycle contract.
- Changes feature, target, or dependency requirements in a way that prevents a previously supported integration from building.

Adding a new public type or function is normally additive. It can still be breaking if it creates ambiguity, changes inference, or alters an existing contract.

## Review and release requirements

Every pull request that changes a public API or documented behavior must:

- Identify affected crates and public items.
- State whether the change is additive, behavior-changing, deprecated, or breaking.
- Include focused tests and update relevant rustdoc/examples.
- Include a migration note for breaking changes.
- Explain the intended version increment in the release PR.

Review the generated release-plz diff before merging it. The release PR is the maintainer approval point for crate versions and changelog entries. Do not infer API compatibility from CI success alone.

## 1.0 readiness gate

Use the [1.0 release readiness checklist](docs/RELEASE_READINESS.md) to track the evidence and maintainer reviews required before a stable release.

Before declaring any crate stable at `1.0.0`, maintainers must review its public API, error and validation contracts, MSRV, supported targets, examples, and known limitations. The review must identify APIs that remain experimental or unsupported. Do not declare the entire workspace stable while a crate or platform integration still has unresolved compatibility guarantees.

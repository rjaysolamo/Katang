# Katang Development Skill

Use this guide when implementing, reviewing, or maintaining Katang.

## Project identity

Katang is a Rust-native, cross-platform animation engine. Keep the shared engine deterministic, platform-independent, and renderer-independent wherever possible.

## Architecture rules

- Put implementation in the crate and module that owns the behavior.
- Keep each module focused; avoid turning crate root files into large implementation files.
- Keep platform APIs and event loops in platform adapters, not shared engine crates.
- Keep rendering backends behind the rendering contracts.
- Prefer typed values and enums over loosely validated strings.
- Preserve deterministic behavior and host-supplied monotonic timestamps.
- Do not add dependencies without a clear need.

## Rust rules

- Follow the workspace MSRV and edition declared in the root Cargo.toml.
- Keep `unsafe_code = "forbid"` intact.
- Avoid `unwrap()`, `expect()`, panics, unused code, and blanket lint suppressions in production code.
- Return meaningful errors and validate inputs at public boundaries.
- Document public APIs and test edge cases.

## Required validation

Run these commands from the repository root before proposing a change:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

If a command cannot run in the current environment, report that explicitly. Never claim a check passed without running it.

## Change discipline

- Inspect the owning crate, related modules, tests, and existing documentation before editing.
- Make the smallest cohesive change.
- Add or update tests with behavior changes.
- Update documentation when public behavior or architecture changes.
- Do not introduce platform-specific source languages into the shared Rust core.
- Keep pull requests focused and describe validation results accurately.

# Contributing to Scylla

Thanks for helping improve Scylla.

## Before opening a pull request

1. Open an issue for substantial changes so the design can be discussed.
2. Keep the shared Rust engine independent of browser, mobile, and renderer-specific dependencies.
3. Keep frame sampling predictable and avoid unnecessary allocations or string parsing in hot paths.
4. Add tests for behavior changes and regression fixes.
5. Update the README or relevant documentation when public behavior changes.
6. Keep dependencies small; explain why a new dependency is needed.

## Rust requirements

- Use the stable toolchain declared in `rust-toolchain.toml`.
- Keep `unsafe` code forbidden unless maintainers explicitly approve a documented architectural need.
- Prefer simple, readable Rust over abstraction layers that do not solve a current problem.
- Use standard Rust error handling. Fallible public functions should return `Result<T, E>`; a crate may expose a short `Result<T>` alias when it has one clear crate-level error type.
- Do not add `anyhow`, `eyre`, or an error-derive framework for simple library errors.
- Do not use `unwrap()` or `expect()` in production library code. Handle errors at the boundary and propagate them with `?`.
- Do not turn infallible operations into `Result` just for consistency. Use `Option` when absence is expected and not an error.

## Required local checks

Run these before submitting a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc
cargo check --workspace --all-targets --all-features
cargo doc --workspace --no-deps
```

For WebAssembly changes:

```bash
rustup target add wasm32-unknown-unknown
cargo build -p scylla-wasm --target wasm32-unknown-unknown --release
```

For dependency or manifest changes, also run:

```bash
cargo audit
cargo deny check
cargo machete
```

See [DEVELOPMENT.md](DEVELOPMENT.md) for tool installation and explanations.

## Maintainer review and approval

Every contribution must be reviewed by the project owner before it is merged.

- Open a pull request for all code, documentation, configuration, and workflow changes. Do not push directly to the main branch.
- The project owner must review the proposed changes and explicitly approve the pull request before it can be merged.
- Passing CI checks does not replace maintainer review or count as approval.
- Be prepared to explain the purpose, design, trade-offs, and tests for your changes.
- Address review feedback and push updates to the same pull request. Request another review when the updates are ready.
- Do not merge your own pull request unless the project owner has explicitly authorized it.
- The project owner may request changes or decline contributions that do not fit Scylla's architecture, quality standards, roadmap, or Code of Conduct.

A pull request is not considered accepted until the project owner has approved it and it is merged.

## Pull requests

- Use a clear, descriptive title.
- Explain the motivation and implementation.
- Include tests for new behavior and bug fixes.
- Call out breaking API changes.
- Keep each change focused and avoid unrelated refactors.
- Ensure required CI checks pass before requesting review.

By participating, you agree to follow the project's [Code of Conduct](CODE_OF_CONDUCT.md).

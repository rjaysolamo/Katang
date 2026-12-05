# Contributing to Scylla

Thanks for your interest in contributing.

## Before opening a pull request

1. Open an issue for substantial changes so the design can be discussed.
2. Keep the browser-independent engine free of browser-specific dependencies.
3. Avoid allocations and string parsing in per-frame hot paths unless benchmarks justify them.
4. Add tests for behavior changes and regression fixes.
5. Update documentation for public API changes.

## Required local checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --workspace --doc
cargo check --workspace --all-targets
```

For WASM changes:

```bash
rustup target add wasm32-unknown-unknown
cargo build -p scylla-wasm --target wasm32-unknown-unknown --release
```

## Pull requests

- Use a clear, descriptive title.
- Explain the motivation and design.
- Include tests and benchmark results where relevant.
- Call out breaking API changes.
- Ensure CI passes before requesting review.

By participating, you agree to follow the project's Code of Conduct.

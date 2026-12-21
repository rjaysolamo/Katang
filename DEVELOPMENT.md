# Rust development and tooling

This guide documents the Rust 2024 toolchain used by KATANG. CI checks both the minimum supported Rust version and the current stable toolchain.

## Toolchain

KATANG uses the Rust 2024 edition and declares Rust 1.85 as its minimum supported Rust version (MSRV). The repository's `rust-toolchain.toml` selects stable for day-to-day development and installs the required components:

- `rustfmt` for consistent formatting.
- `clippy` for static linting.
- `wasm32-unknown-unknown` for compiling the WebAssembly binding.

Install the minimum supported toolchain when checking MSRV compatibility:

```bash
rustup toolchain install 1.85.0 --component rustfmt --component clippy --target wasm32-unknown-unknown
cargo +1.85.0 check --workspace --all-targets --all-features
cargo +1.85.0 test --workspace --all-targets --all-features
```

Install or update the stable development toolchain with:

```bash
rustup toolchain install stable --component rustfmt --component clippy --target wasm32-unknown-unknown
rustup show
rustc --version
cargo --version
rustup component list --installed
rustup target list --installed
```

## Everyday checks

Run these commands from the workspace root:

| Tool | Command | Purpose |
| --- | --- | --- |
| rustfmt | `cargo fmt --all -- --check` | Checks formatting without modifying files |
| Clippy | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Lints all workspace targets and treats warnings as errors |
| Tests | `cargo test --workspace --all-targets --all-features` | Runs unit, integration, and target tests |
| Doc tests | `cargo test --workspace --doc` | Runs examples embedded in Rust documentation |
| Check | `cargo check --workspace --all-targets --all-features` | Type-checks workspace targets |
| Rustdoc | `cargo doc --workspace --no-deps` | Builds workspace API documentation |

To apply formatting after editing:

```bash
cargo fmt --all
```

## Performance benchmark

Run the scheduler tick baseline in the optimized benchmark profile:

```bash
cargo bench -p katang-scheduler --bench tick
```

The benchmark uses only the Rust standard library and existing workspace crates. It prepares the scheduler before timing, then measures repeated frame ticks at 100, 1,000, and 10,000 registered tweens. It reports elapsed nanoseconds per frame and per animation.

Each workload performs one warm-up run followed by five measured runs and reports the median. Setup is repeated outside each timed section where applicable. Treat the output as a local comparison aid, not a portable performance claim or a CI threshold. Compare runs using the same machine, stable toolchain, release settings, and power profile. Do not use benchmark timings as correctness assertions.

## WebAssembly check

```bash
cargo build -p katang-wasm --target wasm32-unknown-unknown --release
```

This verifies the Rust/WASM compilation target. It does not replace browser integration tests.

## Dependency and supply-chain tools

Install the tools once:

```bash
cargo install cargo-audit --locked
cargo install cargo-deny --locked
cargo install cargo-machete --locked
```

Run them when dependencies or manifests change:

```bash
cargo audit
cargo deny check
cargo machete
```

- **cargo-audit** checks dependencies against the RustSec advisory database.
- **cargo-deny** checks advisories, licenses, dependency bans, and registry/source policy using `deny.toml`.
- **cargo-machete** detects dependencies that appear unused.

These are separate checks; passing one does not imply the others passed.

## Error-handling conventions

KATANG is a library workspace. Keep errors explicit and close to the crate that owns them.

- Use the standard library's `Result<T, E>` for operations that can genuinely fail.
- When a crate has one small, clear error type, it may expose `pub type Result<T> = std::result::Result<T, Error>;` to keep signatures short.
- Prefer a small enum when callers need to distinguish a few actionable failure cases.
- Use `?` to propagate errors; handle or translate them at the application/platform boundary.
- Use `Option<T>` for an expected missing value, not as a substitute for an error.
- Do not add `anyhow`, `eyre`, `thiserror`, or a custom error framework for simple cases.
- Do not add fallible return types to infallible operations just to make APIs look uniform.
- Avoid `unwrap()` and `expect()` in production library code. Tests may use assertions to express expected outcomes.

Example for a crate that needs a small error type:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidDuration,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn checked_duration(duration_ms: f64) -> Result<f64> {
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(Error::InvalidDuration);
    }

    Ok(duration_ms)
}
```

Do not create this error type in crates that currently have no fallible operations.

## Suggested local workflow

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc
cargo check --workspace --all-targets --all-features
cargo doc --workspace --no-deps
cargo build -p katang-wasm --target wasm32-unknown-unknown --release
```

Then run `cargo audit`, `cargo deny check`, and `cargo machete` if dependencies or manifests changed.

### CPU renderer benchmark

Run the dependency-free CPU reference renderer baseline in the optimized benchmark profile:

```bash
cargo bench -p katang-render --bench cpu
```

The benchmark renders a fixed 640×360 target with 10, 100, and 500 filled rectangles over 120 frames. It performs one warm-up run and reports median nanoseconds per frame across five measured runs. Compare only on the same machine, toolchain, build profile, and power conditions; the results are not correctness tests or CI thresholds.

### Typed tween and interpolation benchmark

Run the scalar and `Point2` sampling baseline in the optimized benchmark profile:

```bash
cargo bench -p katang-tween --bench sampling
```

The benchmark runs 100,000 samples for each of four cases: scalar interpolation, `Point2` interpolation, eased scalar tween sampling, and eased `Point2` tween sampling. It performs one warm-up run and reports median nanoseconds per sample across five measured runs. Compare only under the same machine, toolchain, build profile, and power conditions; results are not correctness tests or CI thresholds.

# Scylla

**A Rust-native, performance-first web animation engine.**

Scylla is an independent animation engine designed around a browser-independent Rust core, deterministic time progression, typed interpolation, and a thin browser runtime.

> Status: early development / experimental. APIs are not yet stable.

## Design principles

- **Rust owns animation math and state.** Browser APIs are adapters, not the engine.
- **One scheduler.** Active animations share a centralized frame clock.
- **Batch updates.** Calculate first, then commit updates through the browser bridge.
- **Typed values.** Avoid repeated CSS string parsing in the hot path.
- **Measure before optimizing.** Native benchmarks and real-browser benchmarks are separate.

## Workspace

| Crate | Purpose |
| --- | --- |
| `scylla-core` | Animation lifecycle and deterministic progress |
| `scylla-easing` | Easing curves |
| `scylla-interpolate` | Typed interpolation |
| `scylla-timeline` | Timeline scheduling |
| `scylla-wasm` | Browser-facing WASM package |

## Quick start

```rust
use scylla_core::{Animation, AnimationConfig, AnimationState};

let mut animation = Animation::new(AnimationConfig::new(800.0));
assert_eq!(animation.state(), AnimationState::Idle);

animation.play(0.0);
let frame = animation.tick(400.0).expect("active animation");
assert!((frame.progress - 0.5).abs() < f64::EPSILON);
```

## Development

Install stable Rust with `rustfmt`, `clippy`, and the `wasm32-unknown-unknown` target. The repository pins these through `rust-toolchain.toml`.

```bash
rustup show
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --workspace --doc
cargo check --workspace --all-targets
cargo build -p scylla-wasm --target wasm32-unknown-unknown --release
```

Optional supply-chain checks:

```bash
cargo install cargo-audit
cargo audit

cargo install cargo-deny
cargo deny check
```

## Current scope

This initial scaffold focuses on deterministic, browser-independent engine primitives. It does **not** yet ship a DOM adapter, CSS parser, browser scheduler, Canvas renderer, or WebGPU backend. Those should be added only after the core API and browser bridge are benchmarked.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

# Scylla

**A Rust-native, cross-platform animation engine.**

Scylla is an independent animation engine designed around a browser- and UI-independent Rust core, deterministic time progression, typed interpolation, and thin platform runtimes.

> Status: early development / experimental. APIs are not yet stable.

## Design principles

- **Rust owns animation math and state.** Platform APIs are adapters, not the engine.
- **One animation model.** Web, native mobile, and graphics integrations share timing and interpolation semantics.
- **Deterministic time.** Hosts provide monotonic timestamps; the core never owns a platform frame clock.
- **Typed values.** Avoid repeated string parsing in per-frame hot paths.
- **Separate rendering.** DOM, native views, Canvas, and GPU backends consume engine output without changing animation behavior.
- **Measure before optimizing.** Native benchmarks and real-platform benchmarks are separate.

## Workspace

| Crate | Purpose |
| --- | --- |
| `scylla-core` | Animation lifecycle and deterministic progress |
| `scylla-easing` | Easing curves |
| `scylla-interpolate` | Typed interpolation primitives and trait |
| `scylla-tween` | Typed tween composition |
| `scylla-timeline` | Timeline scheduling |
| `scylla-wasm` | Initial WebAssembly binding |

## Quick start

Compose the existing lifecycle, easing, and interpolation primitives with a typed tween:

```rust
use scylla_core::AnimationConfig;
use scylla_easing::Ease;
use scylla_tween::Tween;

let mut tween = Tween::new(0.0_f64, 100.0, AnimationConfig::new(800.0))
    .with_ease(Ease::OutCubic);

tween.play(0.0);
let frame = tween.tick(400.0).expect("active tween");
assert!((frame.value - 87.5).abs() < f64::EPSILON);
```

The host supplies timestamps from its own monotonic clock. The same tween implementation can therefore run under a browser scheduler or a native mobile frame driver.

## Architecture

- `scylla-core`, `scylla-easing`, `scylla-interpolate`, and `scylla-tween` contain platform-independent animation behavior.
- Platform runtimes will own frame scheduling and bridge communication.
- Rendering adapters will translate sampled values into DOM/CSS, native UI, Canvas, or GPU updates.
- The core must not depend on browser APIs, mobile frameworks, graphics APIs, or a particular UI toolkit.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the cross-platform design and implementation sequence.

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

The shared lifecycle, easing, interpolation, timeline, and typed tween primitives are implemented. Browser scheduling, DOM/CSS integration, native mobile bindings, Canvas rendering, and GPU backends remain future work.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

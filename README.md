<p align="center">
  <img src="assets/scylla-brand.svg" alt="Scylla — Animation Tooling for Rust" width="100%">
</p>

# Scylla

**A Rust-native, cross-platform animation engine.**

Scylla is an experimental animation engine built around a platform-independent Rust core, deterministic time progression, typed interpolation, and thin platform runtimes.

## Status

Early development. Public APIs may change. WebAssembly support is a foundation; browser rendering and native mobile integrations are still being developed.

## Design principles

- **Shared Rust engine:** animation math and lifecycle behavior live in Rust.
- **Cross-platform semantics:** hosts share timing, easing, and interpolation behavior.
- **Deterministic time:** platforms provide monotonic timestamps; the engine does not own a platform frame clock.
- **Typed values:** avoid repeated parsing in per-frame hot paths.
- **Separate rendering:** DOM, native views, Canvas, and GPU adapters consume engine output.
- **Simple Rust:** small APIs, standard library error handling, and minimal dependencies.

## Workspace

| Crate | Purpose |
| --- | --- |
| `scylla-core` | Animation lifecycle and deterministic progress |
| `scylla-easing` | Easing curves, including modern back, elastic, and bounce motion |
| `scylla-interpolate` | Typed interpolation primitives |
| `scylla-tween` | Typed tween composition |
| `scylla-timeline` | Timeline scheduling |
| `scylla-wasm` | Initial WebAssembly binding |

## Quick start

```rust
use scylla_core::AnimationConfig;
use scylla_easing::Ease;
use scylla_tween::Tween;

let mut tween = Tween::new(0.0_f64, 100.0, AnimationConfig::new(800.0))
    .with_ease(Ease::OutCubic);
tween.play(0.0);

// Sample from your platform's monotonic frame callback.
if let Some(frame) = tween.tick(400.0) {
    println!("Animated value: {}", frame.value);
}
```

Run the complete example:

```bash
cargo run -p scylla-tween --example basic_tween
```

The host supplies timestamps from its monotonic clock. The same tween logic can run under a browser scheduler or a native mobile frame driver.

## Modern motion

Scylla includes linear, quadratic, cubic, quartic, sinusoidal, exponential, back, elastic, and bounce easing curves. Overshooting curves are useful for expressive interface motion; clamp values at the rendering boundary when the target property has strict bounds (for example, opacity).

## Architecture

The shared engine owns lifecycle, easing, interpolation, and tween behavior. Platform runtimes own frame scheduling and bindings. Rendering adapters apply sampled values to DOM/CSS, native UI, Canvas, or GPU targets.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the platform design and implementation phases. See [USAGE.md](USAGE.md) for integration examples and the easing catalogue.

## Development

Install the stable Rust toolchain and project components:

```bash
rustup toolchain install stable --component rustfmt --component clippy --target wasm32-unknown-unknown
rustup show
```

Run the core checks:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc
cargo check --workspace --all-targets --all-features
cargo doc --workspace --no-deps
cargo build -p scylla-wasm --target wasm32-unknown-unknown --release
```

Or use the helper script with Bash:

```bash
bash tools/scylla.sh check
bash tools/scylla.sh example
bash tools/scylla.sh wasm
```

Dependency and supply-chain checks:

```bash
cargo install cargo-audit --locked
cargo audit

cargo install cargo-deny --locked
cargo deny check

cargo install cargo-machete --locked
cargo machete
```

See [DEVELOPMENT.md](DEVELOPMENT.md) for the full Rust tooling guide and [CONTRIBUTING.md](CONTRIBUTING.md) for contribution requirements.

## Community

Please read the [Code of Conduct](CODE_OF_CONDUCT.md) before participating.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

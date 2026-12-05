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
| `scylla-core` | Animation lifecycle, deterministic progress, and the AnimationDriver extension point |
| `scylla-easing` | Easing curves, including modern back, elastic, and bounce motion |
| `scylla-interpolate` | Typed interpolation primitives |
| `scylla-tween` | Typed tween composition |
| `scylla-timeline` | Timeline scheduling |
| `scylla-scheduler` | Generic multi-animation scheduler with stable handles |
| `scylla-spring` | Analytical damped springs for scalar and 2D values |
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
cargo run -p scylla-scheduler --example basic_scheduler
cargo run -p scylla-spring --example basic_spring
```

The host supplies timestamps from its monotonic clock. The same tween logic can run under a browser scheduler or a native mobile frame driver.

## Spring physics

Use scylla-spring for physically-based motion. It solves underdamped, critically damped, and overdamped springs analytically, supports scalar and 2D values, preserves velocity when retargeted, and implements AnimationDriver so springs can use the M2 scheduler.

```rust
use scylla_spring::{Spring, SpringConfig};

let config = SpringConfig::new(1.0, 170.0, 26.0)?;
let mut spring = Spring::new(0.0_f64, 320.0, config)?;
spring.play(0.0);

if let Some(frame) = spring.tick(16.67) {
    println!("x = {}", frame.value);
}
```

Run cargo run -p scylla-spring --example basic_spring for a complete example.

## Scheduling multiple animations

Use scylla-scheduler when an application needs to drive several animations from one platform frame callback. Each scheduler holds one animation type, assigns stable handles, and samples every entry using the same timestamp.

```rust
use scylla_core::AnimationConfig;
use scylla_easing::Ease;
use scylla_scheduler::Scheduler;
use scylla_tween::Tween;

let mut scheduler = Scheduler::new();
let x = scheduler.add(
    Tween::new(0.0_f64, 320.0, AnimationConfig::new(500.0))
        .with_ease(Ease::OutCubic),
)?;
scheduler.play(x, 0.0)?;

scheduler.tick(16.67, |handle, frame| {
    if handle == x {
        println!("x = {}", frame.value);
    }
});
```

The callback is where an application updates its renderer. The scheduler does not access browser APIs, UI frameworks, or native view objects. See [USAGE.md](USAGE.md) for the full integration guide.

## Modern motion

Scylla includes linear, quadratic, cubic, quartic, sinusoidal, exponential, back, elastic, and bounce easing curves. Overshooting curves are useful for expressive interface motion; clamp values at the rendering boundary when the target property has strict bounds (for example, opacity).

## Architecture

The shared engine owns lifecycle, easing, interpolation, tween behavior, analytical spring physics, and deterministic scheduling. Platform runtimes own frame clocks and bindings. Rendering adapters apply sampled values to DOM/CSS, native UI, Canvas, or GPU targets.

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
bash tools/scylla.sh scheduler-example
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

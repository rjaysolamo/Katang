<p align="center">
  <img src="assets/katang-brand.svg" alt="KATANG — Cross-platform animation engine built with Rust" width="100%">
</p>

# KATANG

**Cross-platform animation engine built with Rust.**

Fast. Precise. Powerful. Everywhere.

`2D · 3D · Motion · GPU · Visual Effects`
**A Rust-native, cross-platform animation engine.**

Katang is an experimental animation engine built around a platform-independent Rust core, deterministic time progression, typed interpolation, and thin platform runtimes.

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
| `katang-core` | Animation lifecycle, deterministic progress, and the AnimationDriver extension point |
| `katang-easing` | Easing curves, including modern back, elastic, and bounce motion |
| `katang-interpolate` | Typed interpolation primitives |
| `katang-transform` | Renderer-independent 3D vectors, quaternion rotations, and transform interpolation |
| `katang-tween` | Typed tween composition |
| `katang-timeline` | Timeline scheduling |
| `katang-scheduler` | Generic multi-animation scheduler with stable handles |
| `katang-spring` | Analytical damped springs for scalar and 2D values |
| `katang-keyframes` | Typed keyframe tracks with per-segment easing, repeat, and reverse playback |
| `katang-transform` | Renderer-independent 3D vectors, quaternion rotations, and transform interpolation |
| `katang-wasm` | Initial WebAssembly binding |

## Quick start

```rust
use katang_core::AnimationConfig;
use katang_easing::Ease;
use katang_tween::Tween;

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
cargo run -p katang-tween --example basic_tween
cargo run -p katang-scheduler --example basic_scheduler
cargo run -p katang-spring --example basic_spring
```

The host supplies timestamps from its monotonic clock. The same tween logic can run under a browser scheduler or a native mobile frame driver.

## Advanced keyframes

The `katang-keyframes` crate supports typed multi-segment tracks, independent easing for each segment, repeat counts, alternating reverse playback, and the shared M2 scheduler lifecycle.

```rust
use katang_easing::Ease;
use katang_keyframes::{Keyframe, KeyframeTrack, PlaybackConfig};

let mut track = KeyframeTrack::new(vec![
    Keyframe::new(0.0, 0.0_f64, Ease::OutCubic),
    Keyframe::new(250.0, 320.0, Ease::InOutSine),
    Keyframe::new(500.0, 120.0, Ease::OutBack),
])?.with_playback(PlaybackConfig {
    repeat_count: 1,
    alternate: true,
})?;
track.play(0.0);
let frame = track.tick(125.0);
```

Run `cargo run -p katang-keyframes --example basic_keyframes` for a complete example.

## Modern motion

Katang includes linear, quadratic, cubic, quartic, sinusoidal, exponential, back, elastic, and bounce easing curves. Overshooting curves are useful for expressive interface motion; clamp values at the rendering boundary when the target property has strict bounds (for example, opacity).

## 3D transforms
## Spring physics

Use katang-spring for physically-based motion. It solves underdamped, critically damped, and overdamped springs analytically, supports scalar and 2D values, preserves velocity when retargeted, and implements AnimationDriver so springs can use the M2 scheduler.

```rust
use katang_spring::{Spring, SpringConfig};

let config = SpringConfig::new(1.0, 170.0, 26.0)?;
let mut spring = Spring::new(0.0_f64, 320.0, config)?;
spring.play(0.0);

if let Some(frame) = spring.tick(16.67) {
    println!("x = {}", frame.value);
}
```

Run cargo run -p katang-spring --example basic_spring for a complete example.

## Scheduling multiple animations

The `katang-transform` crate provides renderer-independent 3D vectors, normalized quaternion rotations, shortest-arc spherical rotation interpolation, and composable translation/rotation/scale transforms. These values can be animated by the same typed tween system without introducing a graphics API dependency.

## Spring physics

Use `katang-spring` for physically-based motion. It solves underdamped, critically damped, and overdamped springs analytically, supports scalar and 2D values, preserves velocity when retargeted, and implements `AnimationDriver` so springs can use the M2 scheduler.

```rust
use katang_spring::{Spring, SpringConfig};

let config = SpringConfig::new(1.0, 170.0, 26.0)?;
let mut spring = Spring::new(0.0_f64, 320.0, config)?;
spring.play(0.0);

if let Some(frame) = spring.tick(16.67) {
    println!("x = {}", frame.value);
}
```

Run `cargo run -p katang-spring --example basic_spring` for a complete example.

## 3D transforms

The `katang-transform` crate provides renderer-independent 3D vectors, normalized quaternion rotations, shortest-arc spherical rotation interpolation, and composable translation/rotation/scale transforms. These values can be animated by the same typed tween system without introducing a graphics API dependency.

## Architecture

The shared engine owns lifecycle, easing, interpolation, tween behavior, and deterministic scheduling. Spatial values and effects are represented as typed Rust data. Platform runtimes own frame clocks and bindings; rendering adapters apply sampled values to DOM/CSS, Canvas, native UI, or GPU targets.
The shared engine owns lifecycle, easing, interpolation, tween behavior, analytical spring physics, and deterministic scheduling. Platform runtimes own frame clocks and bindings. Rendering adapters apply sampled values to DOM/CSS, native UI, Canvas, or GPU targets.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the cross-platform design and roadmap. See [USAGE.md](USAGE.md) for integration examples and the easing catalogue.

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
cargo build -p katang-wasm --target wasm32-unknown-unknown --release
```

Or use the helper script with Bash:

```bash
bash tools/katang.sh check
bash tools/katang.sh example
bash tools/katang.sh scheduler-example
bash tools/katang.sh wasm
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

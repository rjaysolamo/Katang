<p align="center">
  <img src="assets/katang-underwater-banner.svg" alt="KATANG — A Modern Animation Engine in Rust" width="100%">
</p>

# KATANG

**Cross-platform animation engine built with Rust.**

Fast. Precise. Powerful. Everywhere.

`2D · 3D · Motion · GPU · Visual Effects`

KATANG is an experimental, Rust-native animation engine designed around a platform-independent core, deterministic time progression, typed interpolation, and thin platform runtimes.

## Status

Early development. Public APIs may change. The shared Rust core and foundational animation primitives are under active development. Browser rendering, GPU backends, and native mobile integrations are planned milestones.

## Design principles

- **Shared Rust engine:** animation math and lifecycle behavior live in Rust.
- **Cross-platform semantics:** hosts share timing, easing, and interpolation behavior.
- **Deterministic time:** platforms provide monotonic timestamps; the engine does not own a platform frame clock.
- **Typed values:** avoid repeated parsing in per-frame hot paths.
- **Separate rendering:** DOM, native views, Canvas, and GPU adapters consume engine output.
- **Safe and minimal:** forbid unsafe code and keep platform APIs outside the animation core.

## Workspace

| Crate | Purpose |
| --- | --- |
| `katang-core` | Animation lifecycle, deterministic progress, and the AnimationDriver extension point |
| `katang-easing` | Easing curves, including back, elastic, and bounce motion |
| `katang-interpolate` | Typed interpolation primitives |
| `katang-transform` | Renderer-independent 3D vectors, quaternion rotations, and transform interpolation |
| `katang-tween` | Typed tween composition |
| `katang-timeline` | Timeline scheduling |
| `katang-scheduler` | Multi-animation scheduler with stable handles |
| `katang-spring` | Analytical damped springs for scalar and 2D values |
| `katang-keyframes` | Typed keyframe tracks with per-segment easing, repeat, and reverse playback |
| `katang-wasm` | Validated WebAssembly animation and scalar tween bindings |

## Quick start

Add the crates you need to your Rust project:

```bash
cargo add katang-core katang-easing katang-tween
```

Create and sample a tween:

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

Run workspace examples:

```bash
cargo run -p katang-tween --example basic_tween
cargo run -p katang-scheduler --example basic_scheduler
cargo run -p katang-spring --example basic_spring
cargo run -p katang-keyframes --example basic_keyframes
```

## Modern motion

KATANG includes linear, quadratic, cubic, quartic, sinusoidal, exponential, back, elastic, and bounce easing curves. Overshooting curves are useful for expressive interface motion; clamp values at the rendering boundary when the target property has strict bounds, such as opacity.

## Advanced keyframes

The `katang-keyframes` crate supports typed multi-segment tracks, independent easing for each segment, repeat counts, alternating reverse playback, and the shared scheduler lifecycle.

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

## JavaScript and WebAssembly

The `bindings/katang-wasm` crate exposes the shared Rust animation clock and scalar tween API to JavaScript. The TypeScript package in `bindings/katang-wasm/npm` provides a small ergonomic wrapper without reimplementing animation math.

```ts
import { KatangTween } from "@katang/wasm";

const tween = await KatangTween.create({
  from: 0,
  to: 320,
  durationMs: 600,
  easing: "out-cubic",
});

tween.play(performance.now());

function frame(now: number): void {
  const value = tween.tick(now);
  if (value !== null) {
    element.style.transform = `translateX(${value}px)`;
  }
  if (tween.state === "running" || tween.state === "scheduled") {
    requestAnimationFrame(frame);
  }
}

requestAnimationFrame(frame);
```

The host owns frame scheduling and supplies monotonic timestamps. The SDK does not access the DOM or create its own clock. See [the WASM SDK guide](bindings/katang-wasm/npm/README.md) for setup and supported easing names.

## 3D transforms

The `katang-transform` crate provides renderer-independent 3D vectors, normalized quaternion rotations, shortest-arc spherical rotation interpolation, and translation/rotation/scale transforms. These values can be animated by the same typed tween system without introducing a graphics API dependency.

## Architecture and roadmap

The shared engine owns lifecycle, easing, interpolation, tween behavior, spring physics, keyframe playback, and deterministic scheduling. Platform runtimes own frame clocks and bindings. Rendering adapters apply sampled values to DOM/CSS, Canvas, native UI, or GPU targets.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the cross-platform architecture and milestone roadmap. See [USAGE.md](USAGE.md) for integration examples and the easing catalogue.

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
cargo build -p katang-wasm --target wasm32-unknown-unknown --release\ncd bindings/katang-wasm/npm && npm install && npm run build
```

Use the helper script:

```bash
bash tools/katang.sh check
bash tools/katang.sh example
bash tools/katang.sh scheduler-example
bash tools/katang.sh spring-example
bash tools/katang.sh wasm
```

See [DEVELOPMENT.md](DEVELOPMENT.md) for the full Rust tooling guide and [CONTRIBUTING.md](CONTRIBUTING.md) for contribution requirements.

## Community

Please read the [Code of Conduct](CODE_OF_CONDUCT.md) before participating.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

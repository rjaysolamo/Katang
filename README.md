https://github.com/user-attachments/assets/24cd9a15-86c7-4ed7-97ce-59949f9eaf19

# KATANG

**Cross-platform animation engine built with Rust.**

Fast. Precise. Powerful. Everywhere.

`2D · 3D · Motion · GPU · Visual Effects`

KATANG is an experimental, Rust-native animation engine designed around a platform-independent core, deterministic time progression, typed interpolation, and thin platform runtimes.

**Toolchain:** KATANG uses the Rust 2024 edition and requires Rust 1.85 or newer. The CI pipeline checks the Rust 1.85 MSRV as well as current stable.

## Status

KATANG is under active development and its public APIs may change. The repository includes a shared Rust animation core, a deterministic CPU reference renderer, a WebAssembly browser host with Canvas 2D integration, and native Android GLES and iOS Metal rendering adapters.

Automated CI covers host-independent behavior, browser integration, and platform-target compilation/linting. Physical-device GPU parity is tracked separately: the Android GLES and iOS Metal validation issues remain open until results are captured on actual devices. Do not interpret cross-compilation or host tests as proof of physical-GPU correctness.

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
| `katang-text-animation` | Renderer-independent glyph grouping and deterministic text stagger timing |
| `katang-gesture` | Platform-neutral drag, swipe, and two-pointer transform tracking |
| `katang-visual` | Renderer-independent colors, gradients, opacity, blur, shadows, and glow |
| `katang-render` | Rendering contracts, host-driven frame timestamps, and deterministic CPU reference renderer |
| `katang-runtime` | Platform-neutral runtime lifecycle, monotonic frame validation, and suspend/resume coordination |
| `katang-style` | Typed styling primitives, semantic themes, and typography |
| `katang-layout` | Deterministic renderer-independent row and column layout geometry |
| `katang-path` | Validated cubic Bezier segments, connected 2D paths, and tangent sampling |
| `katang-audio` | Validated host-provided audio envelope and frequency-band samples for reactive animation |
| `katang-wasm` | Browser-host timestamp and lifecycle adapter for WebAssembly builds |

See the [API stability and compatibility policy](API_STABILITY.md). See the [crate selection and API usage guide](docs/CRATE_API_GUIDE.md) for crate responsibilities, timing contracts, validation behavior, and platform boundaries. See [the audio-reactive integration guide](docs/AUDIO_REACTIVE.md) for host responsibilities and a complete sample flow. See [the animation primitives guide](docs/ANIMATION_PRIMITIVES.md) for lifecycle, easing, interpolation, tween, timeline, and reduced-motion integration. See [the springs, keyframes, and paths guide](docs/SPRINGS_KEYFRAMES_PATHS.md) for target-driven motion, authored tracks, and curve sampling. See the [runtime lifecycle guide](docs/RUNTIME_LIFECYCLE.md) for host frame callbacks, lifecycle transitions, and scheduler integration.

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
cargo run -p katang-render --example cpu_frame
```

## Rust-native styling

The `katang-style` crate provides typed styling values and semantic theme
tokens without depending on CSS, browser APIs, or a UI framework. Its built-in
light and dark themes expose semantic color roles; applications can define
custom palettes and translate them at their rendering boundary.

This is a styling model, not a layout engine or a promise that a host platform
does not use its own styling technology.

## Rust-native typography

The `katang-style` crate also models text presentation with typed font weight, font style, size, line height, letter spacing, color, and alignment values. These are renderer-independent properties; font loading, shaping, and glyph rasterization belong to a rendering backend.

## Rust-native layout

The `katang-style` crate models flex direction, wrapping, item alignment, main-axis distribution, and non-negative spacing gaps as typed Rust values. The `katang-layout` crate consumes those existing types and measured child sizes to calculate deterministic row and column bounds. Its first version supports single-line layout, pixel gaps, constraints, alignment, and justification; wrapping, text measurement, and non-pixel gap resolution are explicit unsupported boundaries.

## Rust-native path geometry

The `katang-path` crate provides validated cubic Bezier segments and a builder
for connected 2D paths. It exposes deterministic point, derivative, unit
tangent, and heading samples using segment-local Bezier progress. Adaptive
arc-length estimates return conservative chord/control-polygon bounds and
stop only when the requested absolute interval width is met within a fixed
work budget. Distance-based path sampling and time-based path following are
separate follow-up work and must reuse the existing host-supplied animation
clock.

## Rust-native responsive styling

The `katang-style` crate provides generic responsive values with validated logical-pixel breakpoints. A host supplies available width, and KATANG deterministically selects the matching style, typography, or layout value. KATANG does not inspect windows, generate media queries, or perform layout.

## Reusable component styles

The `katang-style` crate groups typed container, typography, and layout
properties into reusable component bundles for buttons, cards, and inputs.
Semantic variants and input states describe intent; host renderers remain
responsible for theme mapping, interaction behavior, and platform rendering.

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

## Text animation

The `katang-text-animation` crate consumes shaped glyph ranges from an external
text stack and calculates deterministic per-glyph stagger start times. It can
group by glyph, character cluster, word, or line, with forward or reverse order.
Font shaping, rasterization, rendering, and frame timing remain outside KATANG.

## Gesture input

The `katang-gesture` crate accepts host-translated pointer samples with monotonic timestamps and tracks drag, swipe, and fixed-pair two-pointer transforms. Two-pointer output includes centroid translation, relative scale, and signed rotation; hosts own event listeners and report pointer release or cancellation. The shared crate owns no platform APIs or clock.

## Visual effects

The `katang-visual` crate provides typed Rust values for visual parameters. It keeps effect data independent of a rendering backend and implements the shared interpolation trait for animatable values.

```rust
use katang_interpolate::Interpolate;
use katang_visual::{Blur, Color, Glow, Opacity};

let blur = Blur::interpolate(Blur::new(0.0), Blur::new(16.0), 0.5);
let opacity = Opacity::interpolate(Opacity::new(0.0), Opacity::new(1.0), 0.5);
let glow = Glow::new(24.0, 0.8, Color::new(0.2, 0.6, 1.0, 1.0));

assert_eq!(blur.radius, 8.0);
assert_eq!(opacity.value(), 0.5);
assert_eq!(glow.intensity, 0.8);
```

Color channels and opacity are normalized. Blur, shadow, and glow dimensions are finite and non-negative. Linear gradients validate their ordered stops.

The `M14_VISUAL_FILTER_AUDIT.md` document records the current renderer capability review and the requirements for adding executable filter descriptions without implying unsupported backend behavior.

## Rendering foundation

The `katang-render` crate defines backend-independent draw commands and a deterministic CPU reference renderer. The first version supports target clearing, filled rectangles, clipping, and straight-alpha RGBA compositing.

The host owns its event loop and supplies monotonic frame timestamps through the `FrameDriver` contract. Katang does not create threads, timers, windows, or platform event loops.

```rust
use katang_render::{
    CpuRenderer, DrawCommand, Rect, RenderBackend, RenderFrame, RenderSize,
};
use katang_visual::Color;

let mut renderer = CpuRenderer::new(RenderSize::new(320, 200))?;
let mut frame = RenderFrame::new();
frame.push(DrawCommand::Clear(Color::BLACK));
frame.push(DrawCommand::FillRect {
    rect: Rect::new(20.0, 20.0, 120.0, 80.0),
    color: Color::new(0.2, 0.6, 1.0, 0.85),
});
let output = renderer.render(&frame)?;
assert_eq!(output.size().width, 320);
```

The CPU backend is a correctness baseline, not a performance renderer. GPU acceleration and native surface integration remain later milestones.

## Native runtime boundary

The `katang-runtime` crate coordinates host-driven frame callbacks with runtime lifecycle. It validates monotonic timestamps, calculates frame deltas, supports suspend/resume without counting background time, and stops requesting frames when the callback reports no active work. Its `ScheduledRuntime` bridge advances the shared scheduler from each accepted host frame and keeps delayed or running animations requesting frames. The host still owns the native event loop and supplies timestamps; this crate does not bind to a specific operating system or graphics API.

## Native rendering contract

The `NATIVE_RENDER.md` document defines the ownership and lifecycle boundary
for future native rendering backends, including surface resize, frame
submission, backpressure, GPU resource lifetime, pixel formats, and recovery.
It deliberately keeps native graphics APIs outside the shared Rust crates.

The `NATIVE_GPU_BOUNDARY.md` document compares the current Android GLES and
iOS Metal implementations and records why a shared asynchronous submission
API is not yet justified.

The `M15_BROWSER_RENDER_BOUNDARY_AUDIT.md` document reviews the current
WebAssembly, CPU, Android GLES, and iOS Metal boundaries and defines the
smallest safe sequence for browser rendering, Canvas fallback, resize, and
optional WebGPU recovery.

## 3D transforms

The `katang-transform` crate provides renderer-independent 3D vectors, normalized quaternion rotations, shortest-arc spherical rotation interpolation, and translation/rotation/scale transforms. These values can be animated by the same typed tween system without introducing a graphics API dependency.

## Architecture and roadmap

The shared Rust engine owns lifecycle, easing, interpolation, tween behavior, spring physics, keyframe playback, and deterministic scheduling. Rust rendering adapters apply sampled values to native and GPU targets.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the cross-platform architecture and milestone roadmap. See [NATIVE_HOST.md](NATIVE_HOST.md) for the native frame/lifecycle adapter contract. See [USAGE.md](USAGE.md) for integration examples and the easing catalogue. See the [platform integration guide](docs/PLATFORM_INTEGRATION.md) for Android and iOS setup, lifecycle ownership, rendering boundaries, and validation procedures.

## Performance baselines

KATANG includes a dependency-free scheduler tick microbenchmark. It measures the cost of advancing 100, 1,000, and 10,000 active typed tweens over a fixed number of host-supplied frames. The benchmark reports observations only; it does not define machine-independent performance guarantees or CI pass/fail thresholds.

Run it in release mode with:

```bash
cargo bench -p katang-scheduler --bench tick
```

Compare results only on the same machine, Rust toolchain, build profile, and power conditions. Benchmark results are not correctness tests.

### CPU renderer baseline

A dependency-free benchmark measures the CPU reference renderer at a fixed 640×360 target with 10, 100, and 500 filled rectangles. It reports median nanoseconds per frame across five measured runs after one warm-up and is intended for same-machine comparisons, not portable performance claims or CI thresholds.

Run it with:

```bash
cargo bench -p katang-render --bench cpu
```

### Typed tween and interpolation baseline

A dependency-free benchmark measures scalar and `Point2` interpolation separately from complete eased tween sampling. Each case runs 100,000 samples and reports median nanoseconds per sample across five measured runs after one warm-up.

Run it with:

```bash
cargo bench -p katang-tween --bench sampling
```

Compare results only on the same machine, toolchain, build profile, and power conditions. These measurements are observational and do not create CI performance thresholds.

## Development

Install the stable Rust toolchain and project components:

```bash
rustup toolchain install stable --component rustfmt --component clippy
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
```

Use the helper script:

```bash
bash tools/katang.sh check
bash tools/katang.sh example
bash tools/katang.sh scheduler-example
bash tools/katang.sh spring-example
bash tools/katang.sh render-example
```

See [DEVELOPMENT.md](DEVELOPMENT.md) for the full Rust tooling guide and [CONTRIBUTING.md](CONTRIBUTING.md) for contribution requirements.

## Component state transitions

The `katang-style` crate provides deterministic typed transitions for animatable component properties. `StyleTransition<T>` reuses KATANG's shared tween, easing, and interpolation primitives; hosts supply monotonic timestamps for playback and sampling. Transitions can be paused, resumed, cancelled, and retargeted from the most recently sampled value when an interaction interrupts an in-flight change. The API does not own clocks, render components, or prescribe platform interaction behavior.

```rust
use katang_easing::Ease;
use katang_style::{StyleTransition, TransitionSpec};

let spec = TransitionSpec::new(180.0, Ease::OutCubic);
let mut opacity = StyleTransition::new(0.0_f64, 1.0, spec);
opacity.play(0.0);
let frame = opacity.tick(90.0);
assert_eq!(frame.map(|sample| sample.value), Some(0.875));
```

## Community

Please read the [Code of Conduct](CODE_OF_CONDUCT.md) before participating.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

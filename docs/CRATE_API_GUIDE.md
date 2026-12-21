# Crate selection and API usage

This guide maps Katang's existing crates to common integration tasks. It complements the
[README](../README.md), the [architecture overview](../ARCHITECTURE.md), and the focused
guides linked below; it does not define additional APIs or promise backend capabilities.

## Choose the crate for the job

| Crate | Use it for | Important boundary |
| --- | --- | --- |
| [katang-core](https://docs.rs/katang-core) | Animation lifecycle, progress, and the `AnimationDriver` contract | No clock, timer, thread, or platform callback is created. |
| [katang-easing](https://docs.rs/katang-easing) | Mapping normalized progress through an easing curve | Back, elastic, and bounce curves may overshoot; clamp at a property boundary when needed. |
| [katang-interpolate](https://docs.rs/katang-interpolate) | Typed interpolation of values such as scalars and `Point2` | Interpolation is separate from timing and rendering. |
| [katang-tween](https://docs.rs/katang-tween) | Animate one typed value between endpoints | Combines core lifecycle, easing, and interpolation; default easing is linear. |
| [katang-timeline](https://docs.rs/katang-timeline) | Start core animations at offsets from one timeline start | It is an offset-based collection, not a labelled sequencing or conflict-resolution system. |
| [katang-scheduler](https://docs.rs/katang-scheduler) | Advance multiple animation drivers and manage stable handles | The host still supplies each frame timestamp. |
| [katang-spring](https://docs.rs/katang-spring) | Analytical damped motion toward a target | Use its documented spring parameters and sample using the same host clock domain. |
| [katang-keyframes](https://docs.rs/katang-keyframes) | Authored multi-segment value tracks and repeat/reverse playback | Keyframe offsets are finite, strictly increasing milliseconds; the first offset is zero. |
| [katang-path](https://docs.rs/katang-path) | Validated 2D cubic Bezier geometry and path sampling | Bezier parameter progress is not distance progress; bounded arc-length estimation can return an error if tolerance is not met. |
| [katang-transform](https://docs.rs/katang-transform) | Renderer-independent spatial vectors, rotations, and transforms | Supplies math and interpolation values, not a scene renderer. |
| [katang-visual](https://docs.rs/katang-visual) | Typed colors, opacity, gradients, blur, shadows, and glow values | Describes visual parameters; a backend decides how to render them. |
| [katang-style](https://docs.rs/katang-style) | Semantic themes, typography, responsive values, component styles, and transitions | Style intent is not CSS generation, text shaping, event handling, or layout calculation. |
| [katang-layout](https://docs.rs/katang-layout) | Single-line row/column geometry from measured child sizes | The host measures and renders children; wrapping and non-pixel gap resolution are unsupported. |
| [katang-text-animation](https://docs.rs/katang-text-animation) | Grouping supplied glyph ranges and calculating stagger offsets | Font shaping, glyph rasterization, and text layout belong to an external text stack. |
| [katang-gesture](https://docs.rs/katang-gesture) | Deterministic drag, swipe, and two-pointer tracking | The host translates events, coordinates, pointer identity, cancellation, and timestamps. |
| [katang-audio](https://docs.rs/katang-audio) | Validated audio envelope and frequency-band samples | Accepts analysis results; it does not capture, decode, play, or analyze audio. |
| [katang-render](https://docs.rs/katang-render) | Backend-independent draw commands, frame contracts, CPU reference rendering, validated asset descriptors, host-managed load states, and bounded asset caching | The CPU renderer is a correctness baseline, not a GPU-accelerated renderer. Asset I/O and decoded/GPU memory accounting remain host/backend responsibilities. |
| [katang-runtime](https://docs.rs/katang-runtime) | Host-driven frame and suspend/resume lifecycle coordination | The host owns the event loop and frame scheduling. |
| [katang-wasm](https://docs.rs/katang-wasm) | Browser timestamp, lifecycle, canvas-surface, and Canvas 2D command boundary | Browser bindings are compiled for `wasm32`; the browser owns animation-frame callbacks and DOM events. |

## The shared timing contract

Most animation APIs accept timestamps in milliseconds. Supply timestamps from one monotonic
clock domain for the complete lifetime of an animation. Do not mix wall-clock time,
timestamps from different clocks, or different units.

A typical host integration is:

1. Create the animation or driver with its configuration.
2. Start it with the host's current monotonic timestamp.
3. On each host frame callback, pass a timestamp from that same clock to `tick` or the
   relevant driver method.
4. Apply the sampled value to the host's view or scene.
5. Request another frame only while work remains; stop or suspend when the host lifecycle
   requires it.

KATANG does not create timers, threads, windows, browser event listeners, or native event
loops. The host is responsible for frame scheduling and for translating platform events into
the platform-neutral inputs expected by the relevant crate.

`katang-render::FrameTimestamp` is a separate rendering boundary that stores monotonic
nanoseconds. Convert units deliberately when moving between that API and animation APIs
documented in milliseconds.

## Validation and errors

Use each crate's own documented error type and constructor contract. Fallible constructors
and operations validate the inputs relevant to that API; propagate their errors or handle
them at the integration boundary. Do not assume every invalid value has the same behavior:

- Some APIs return a typed error for invalid or unsupported input (for example, path
  construction/sampling, layout calculation, gesture samples, and audio samples).
- Some numeric sampling APIs define normalization behavior in their rustdoc (for example,
  easing and interpolation clamp finite progress and define behavior for non-finite progress).
- Some lifecycle APIs ignore invalid timestamps or normalize invalid duration/delay values,
  as documented by `katang-core`.

Read the selected crate's rustdoc before relying on a particular validation rule. Never infer
that a behavior documented by one crate applies to every other crate.

## Feature and platform availability

The current workspace manifests do not declare Cargo `[features]` for these crates. Do not
invent feature names in downstream manifests. The `katang-wasm` manifest has browser
dependencies under `cfg(target_arch = "wasm32")`; its browser host modules are available
for WebAssembly builds, while its platform-neutral surface and command types can be used
without claiming access to the browser DOM.

Platform-specific rendering and event integration remain host responsibilities unless a
crate's public API explicitly exposes that adapter.

## Further guides

- [Animation primitives](ANIMATION_PRIMITIVES.md): lifecycle, easing, interpolation, tweens,
  and timeline composition.
- [Springs, keyframes, and paths](SPRINGS_KEYFRAMES_PATHS.md): target-driven motion,
  authored tracks, and curve sampling.
- [Runtime lifecycle](RUNTIME_LIFECYCLE.md): host frame callbacks and suspend/resume.
- [Audio-reactive integration](AUDIO_REACTIVE.md): host-provided analysis samples.
- [Native host contract](../NATIVE_HOST.md): native frame and lifecycle responsibilities.
- [Native rendering contract](../NATIVE_RENDER.md): rendering ownership and resource lifetime.
- [WebAssembly boundary audit](../M15_BROWSER_RENDER_BOUNDARY_AUDIT.md): current browser
  integration and supported boundaries.

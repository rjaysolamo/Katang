# Katang cross-platform architecture

## Product goal

Build one Rust-native animation engine whose animation semantics are shared across web, desktop, and mobile. Katang should support modern 2D motion, 3D transforms, visual effects, and high-throughput rendering without coupling its core to a specific UI framework or graphics API.

## Architectural layers

### 1. Animation core (Rust)

Owns deterministic time progression, lifecycle, easing, interpolation, tweens, timelines, spring motion, and scheduling. The workspace responsibilities are:

- Lifecycle and monotonic-time progression (`katang-core`)
- Easing curves (`katang-easing`)
- Typed value interpolation (`katang-interpolate`)
- Typed tween composition (`katang-tween`)
- Sequencing and orchestration (`katang-timeline`, `katang-scheduler`)
- Analytical damped spring motion (`katang-spring`)
- Typed keyframe tracks and playback composition (`katang-keyframes`)
- Renderer-independent color, gradient, opacity, blur, shadow, and glow values (`katang-visual`)
- Backend-independent draw commands and deterministic CPU reference rendering (`katang-render`)
- Host lifecycle and monotonic frame coordination (`katang-runtime`)

The engine must remain safe, deterministic for supplied timestamps, allocation-conscious during sampling, and independent of platform/UI APIs.

### 2. Spatial and visual model (Rust)

Owns renderer-independent values such as 2D/3D vectors, transforms, colors, gradients, effect parameters, and keyframe data. These are plain data and math primitives; they do not create GPU resources or issue draw calls.

Current foundation:
- `katang-interpolate`: typed interpolation and 2D points.
- `katang-transform`: 3D vectors, normalized quaternions, shortest-arc spherical rotation interpolation, and composable 3D transforms.

### 3. Rendering foundation (Rust)

The `katang-render` crate defines draw commands, a backend contract, a host-driven frame callback contract, and a deterministic CPU reference renderer. The initial CPU path supports clear, filled rectangles, clipping, and straight-alpha RGBA compositing. It provides a correctness oracle before GPU acceleration is introduced.

The host owns the event loop and supplies monotonic frame timestamps. The rendering crate does not create timers, threads, windows, or platform resources.

### 4. Platform runtimes

The `katang-runtime` crate provides the platform-neutral lifecycle boundary: start, suspend, resume, stop, monotonic timestamp validation, and frame-demand signaling. Its `ScheduledRuntime` bridge advances `katang-scheduler` using the host timestamp and reports whether scheduled or running animations still need frames. Native hosts adapt their own callbacks into this contract. The crate intentionally does not own OS event loops or platform resources.

Translate platform frame callbacks into monotonic timestamps and advance the shared engine. Native hosts must follow the lifecycle, frame-demand, clock, and threading rules in [NATIVE_HOST.md](NATIVE_HOST.md):
- Native: iOS/Android frame drivers behind thin platform adapters.
- Desktop: platform frame drivers.

A stable C ABI is not part of the current M7 contract; it requires a separately designed and versioned FFI boundary.

Runtimes must not reimplement easing, interpolation, or lifecycle semantics.

### 5. Rendering backends

Consume sampled values and apply them to targets:
- GPU rendering backends where supported.
- Native GPU backends behind platform-specific adapters.
- A CPU/reference path for deterministic tests and unsupported devices.

Rendering backends own resource lifetime, batching, property mapping, and GPU synchronization. The animation core does not.

## Visual effects model

Neon/glow, blur, shadows, gradients, particles, and lighting should be represented as renderer-independent animated parameters first. Backends may implement those parameters differently according to their capabilities. Unsupported effects must degrade predictably rather than silently changing animation timing.

## Cross-platform invariants

- Hosts supply monotonic timestamps; never use wall-clock time for frame progression.
- Identical timestamps and inputs produce identical engine samples on every platform.
- Rendering adapters cannot mutate animation timing or easing.
- GPU work is downstream from sampling and must not block the animation scheduler.
- Device loss, backgrounding, and app lifecycle events are handled by the runtime/backend boundary.
- The CPU/reference path remains available for tests and fallback rendering.

## Roadmap

1. **M1 — Motion foundation:** easing, interpolation, tweening, and timelines. Completed.
2. **M2 — Animation scheduler:** stable handles and multi-animation lifecycle. Completed.
3. **M3 — Spring physics:** analytical damped springs for typed values. Completed.
4. **M4 — Advanced keyframes:** typed tracks, per-segment easing, repeat/reverse playback, and scheduler integration. Completed.
5. **M5 — Visual effects model:** renderer-independent Rust types for color, gradients, opacity, blur, shadow, and glow. Completed.
6. **M6 — Rendering foundation:** Rust rendering interfaces, host-driven frame contract, and CPU reference backend. Completed.
7. **M7 — Native platform support:** Rust-native frame lifecycle and platform integration boundaries. In progress.
8. **M8 — Performance and v1.0:** profiling, benchmarks, API stabilization, and release readiness.

Each milestone ships in a reviewable PR with tests and documentation. GPU acceleration remains a rendering capability, not a requirement for the core crate to compile.

## Rust-native styling and typography

The `katang-style` crate owns renderer-independent style values, semantic
theme tokens, typography properties, and layout intent. It may depend on shared visual
primitives such as `Color` and `Opacity`, but must not depend on Dioxus,
browser APIs, CSS parsing, font engines, or a platform renderer.

- Theme data is typed Rust data with explicit semantic roles.
- Typography uses typed font weights, slant, alignment, and shared length values.
- Layout uses typed flex direction, wrapping, alignment, distribution, and validated gaps.
- Responsive values use validated logical-pixel breakpoints; the host supplies available width and KATANG selects the matching value deterministically.
- Layout values describe intent; geometry calculation remains a separate capability.
- Built-in light and dark palettes are defaults, not global mutable state.
- Applications may construct custom themes and text styles.
- Rendering adapters translate style values at the platform edge.
- Font loading, text shaping, glyph rasterization, and layout remain separate capabilities.
- Responsive value selection does not measure windows, generate media queries, or perform layout.

## Data flow

1. Application creates animation and renderer-independent values.
2. Platform runtime receives a frame callback and supplies a monotonic timestamp.
3. The shared Rust engine samples active animations and emits typed values.
4. Rust rendering backends apply those values to native or GPU targets.
5. The runtime requests another frame only while active work remains.

## Phase plan

- **M1 — Motion foundation:** completed.
- **M2 — Animation scheduler:** completed.
- **M3 — Spring physics:** completed.
- **M4 — Advanced keyframes:** completed.
- **M5 — Visual effects model:** completed; renderer-independent Rust visual parameter types.
- **M6 — Rendering foundation:** completed; Rust rendering interfaces, host-driven frame contract, and CPU reference backend.
- **M7 — Native platform support:** in progress; platform-neutral runtime lifecycle, scheduler integration, monotonic frame validation, and suspend/resume coordination.
- **M8 — Performance and v1.0:** planned; profiling, benchmarks, and API stabilization.

Every platform runtime consumes the shared Rust animation semantics rather than reimplementing timing, easing, or interpolation.

## Cross-platform correctness

- Hosts supply monotonic timestamps; wall-clock time is never used for frame progression.
- A given input timestamp sequence must produce the same sampled values on every platform.
- Pause/resume and cancellation semantics stay in the shared core.
- Rendering adapters must not mutate tween timing or easing.
- Platform lifecycle events must explicitly pause, resume, or cancel runtime work.
- Tests should cover native Rust behavior first, then renderer and device-level behavior.

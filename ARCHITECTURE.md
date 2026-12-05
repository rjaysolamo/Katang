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

The engine must remain safe, deterministic for supplied timestamps, allocation-conscious during sampling, and independent of platform/UI APIs.

### 2. Spatial and visual model (Rust)

Owns renderer-independent values such as 2D/3D vectors, transforms, colors, gradients, effect parameters, and keyframe data. These are plain data and math primitives; they do not create GPU resources or issue draw calls.

Current foundation:
- `katang-interpolate`: typed interpolation and 2D points.
- `katang-transform`: 3D vectors, normalized quaternions, shortest-arc spherical rotation interpolation, and composable 3D transforms.

### 3. Platform runtimes

Translate platform frame callbacks into monotonic timestamps and advance the shared engine:
- Web: WASM + JavaScript/TypeScript facade + requestAnimationFrame.
- Native: iOS/Android frame drivers and a stable native ABI.
- Desktop: platform frame drivers.
- Frameworks: React Native and Flutter adapters.

Runtimes must not reimplement easing, interpolation, or lifecycle semantics.

### 4. Rendering backends

Consume sampled values and apply them to targets:
- DOM/CSS for interface animation.
- Canvas/2D for vector and raster scenes.
- WebGPU for browser GPU rendering where available.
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
5. **M5 — WebAssembly SDK:** validated WASM bindings and a JavaScript/TypeScript package. In progress.
6. **M6 — Browser runtime:** requestAnimationFrame driver, DOM/CSS adapters, and browser integration tests.
7. **M7 — Native platform support:** native frame drivers and bindings for iOS and Android.
8. **M8 — Performance and v1.0:** profiling, benchmarks, API stabilization, and release readiness.

Each milestone ships in a reviewable PR with tests and documentation. GPU acceleration remains a rendering capability, not a requirement for the core crate to compile.

## Data flow

1. Application creates animation and spatial/effect values.
2. Platform runtime receives a frame callback.
3. Runtime samples the shared engine using a monotonic timestamp.
4. Engine emits typed values.
5. Renderer batches and applies values to DOM, Canvas, native UI, or GPU resources.
6. Runtime requests another frame only while active work remains.
3. Runtime samples the shared engine with a monotonic timestamp.
4. Engine emits typed values and completion state.
5. Adapter batches and applies updates to the target renderer.
6. Runtime stops requesting frames when no active work remains.

## Phase plan

- **M1 — Motion foundation:** completed.
- **M2 — Animation scheduler:** completed.
- **M3 — Spring physics:** completed.
- **M4 — Advanced keyframes:** completed.
- **M5 — WebAssembly SDK:** in progress; validated Rust bindings and a TypeScript package.
- **M6 — Browser runtime:** planned; requestAnimationFrame integration and DOM/CSS adapters.
- **M7 — Native platform support:** planned; native frame drivers and bindings.
- **M8 — Performance and v1.0:** planned; profiling, benchmarks, and API stabilization.

Every platform runtime consumes the shared Rust animation semantics rather than reimplementing timing, easing, or interpolation.

## Cross-platform correctness

- Hosts supply monotonic timestamps; wall-clock time is never used for frame progression.
- A given input timestamp sequence must produce the same sampled values on every platform.
- Pause/resume and cancellation semantics stay in the shared core.
- Rendering adapters must not mutate tween timing or easing.
- Platform lifecycle events must explicitly pause, resume, or cancel runtime work.
- Tests should cover native Rust behavior first, then WASM/browser and device-level behavior.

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

1. **M1 — Motion foundation:** easing, interpolation, tweening, timelines, documentation. Completed.
2. **M2 — Animation scheduler:** stable handles and multi-animation lifecycle. Merged.
3. **M3 — Spatial foundation:** 3D vectors, quaternion rotation, transform interpolation, and math tests. In progress.
4. **M4 — Visual model:** colors, gradients, opacity, blur, shadow, glow, and effect parameter interpolation.
5. **M5 — Web runtime:** WASM API, browser frame driver, JS/TS package, and DOM adapter.
6. **M6 — 2D renderer:** Canvas renderer, batching, paths, and particle primitives.
7. **M7 — GPU renderer:** WebGPU backend and native backend interfaces, with CPU fallback.
8. **M8 — Advanced motion:** keyframes, spring dynamics, repeat/reverse, motion paths, stagger, and orchestration.
9. **M9 — Native integrations:** iOS, Android, desktop, React Native, and Flutter runtime adapters.

Each milestone should ship in a reviewable PR with tests and docs. GPU acceleration is a rendering capability, not a requirement for the core crate to compile.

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

1. **M1 — Motion foundation:** easing, interpolation, typed tweens, and timelines.
2. **M2 — Animation scheduler:** stable handles, lifecycle operations, and shared deterministic ticking.
3. **M3 — Spring physics:** analytical underdamped, critically damped, and overdamped motion for typed values.
4. **M4 — Advanced keyframes:** typed keyframe tracks, per-segment easing, repeat/reverse, and scheduler integration. In progress.
5. **M5 — WebAssembly SDK:** stable JavaScript/TypeScript-facing API and package.
6. **M6 — Browser runtime:** requestAnimationFrame driver, DOM/CSS adapters, and browser tests.
7. **M7 — Native platform support:** native frame drivers and bindings for iOS and Android.
8. **M8 — Performance and v1.0:** profiling, benchmarks, API stabilization, and release readiness.

Each milestone builds on the shared Rust engine. Platform runtimes and rendering adapters must consume the same animation semantics rather than reimplementing them.

## Cross-platform correctness

- Hosts supply monotonic timestamps; wall-clock time is never used for frame progression.
- A given input timestamp sequence must produce the same sampled values on every platform.
- Pause/resume and cancellation semantics stay in the shared core.
- Rendering adapters must not mutate tween timing or easing.
- Platform lifecycle events must explicitly pause, resume, or cancel runtime work.
- Tests should cover native Rust behavior first, then WASM/browser and device-level behavior.

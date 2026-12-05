# Scylla cross-platform architecture

## Goal

Provide one deterministic Rust animation engine for web, native iOS and Android, React Native, Flutter, and graphics workloads. Platform integrations must not fork animation semantics.

## Architectural boundaries

### 1. Shared engine (Rust)

The platform-independent workspace owns:

- Lifecycle and monotonic-time progression (`scylla-core`)
- Easing curves (`scylla-easing`)
- Typed value interpolation (`scylla-interpolate`)
- Typed tween composition (`scylla-tween`)
- Sequencing and orchestration (`scylla-timeline`, `scylla-scheduler`)
- Analytical damped spring motion (`scylla-spring`)

The engine must remain safe Rust, deterministic for a supplied timestamp, allocation-conscious in frame sampling, and free of platform/UI dependencies.

### 2. Platform runtimes

A runtime translates a platform's frame callback into a monotonic timestamp, advances active engine objects, and batches sampled values for its adapter.

Planned integrations:

- Web: WebAssembly package, JavaScript/TypeScript facade, and `requestAnimationFrame` driver.
- Native iOS and Android: native frame drivers with a stable C ABI or generated language bindings.
- React Native: a native module/worklet integration that avoids routing every frame through the JS bridge.
- Flutter: Dart FFI/native integration with explicit lifecycle and thread ownership.

No runtime should implement its own easing, interpolation, or lifecycle state machine.

### 3. Rendering adapters

Rendering is downstream from animation sampling:

- DOM/CSS adapter for web UI properties.
- Native-view adapters for platform UI components.
- Canvas adapter for 2D graphics.
- Optional GPU backends (WebGPU and native graphics APIs) for high-volume rendering.

Adapters own property mapping, batching, renderer resource lifetime, and platform-specific constraints. They do not own animation time or easing.

## Data flow

1. Application creates typed tweens/timelines.
2. Platform runtime receives a frame callback.
3. Runtime samples the shared engine with a monotonic timestamp.
4. Engine emits typed values and completion state.
5. Adapter batches and applies updates to the target renderer.
6. Runtime stops requesting frames when no active work remains.

## Phase plan

1. **M1 — Motion foundation:** easing, interpolation, typed tweens, and timelines.
2. **M2 — Animation scheduler:** stable handles, lifecycle operations, and shared deterministic ticking.
3. **M3 — Spring physics:** analytical underdamped, critically damped, and overdamped motion for typed values.
4. **M4 — Advanced keyframes:** keyframe tracks, repeat/reverse, and composition.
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

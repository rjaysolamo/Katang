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
- Sequencing and orchestration (`scylla-timeline`, with future scheduler work)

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

1. **Typed tween composition:** introduce a reusable interpolation trait and compose core lifecycle, easing, and interpolation without changing the existing core API.
2. **Scheduler:** manage many active animations, stable handles, cancellation, pause/resume, and batched frame output.
3. **Web runtime:** browser frame scheduling, JS/TypeScript API, DOM/CSS adapter, and browser integration tests.
4. **Native runtime:** shared native ABI, iOS/Android frame drivers, and lifecycle/threading tests.
5. **Framework integrations:** React Native and Flutter packages and examples.
6. **Graphics:** Canvas first, then optional WebGPU/native GPU adapters.
7. **Advanced motion:** springs, keyframes, repeat/reverse, sequences, parallel groups, stagger, and motion paths.

## Cross-platform correctness

- Hosts supply monotonic timestamps; wall-clock time is never used for frame progression.
- A given input timestamp sequence must produce the same sampled values on every platform.
- Pause/resume and cancellation semantics stay in the shared core.
- Rendering adapters must not mutate tween timing or easing.
- Platform lifecycle events must explicitly pause, resume, or cancel runtime work.
- Tests should cover native Rust behavior first, then WASM/browser and device-level behavior.

# M15 Browser Rendering and Surface Boundary Audit

## Purpose

Review the existing shared renderer, WebAssembly frame adapter, Android GLES surface lifecycle, and iOS Metal surface/submission boundary before adding browser rendering APIs.

This is an architecture audit only. It does not introduce a renderer trait, browser binding dependency, Canvas/WebGPU implementation, or JavaScript glue.

## Current contracts

### Shared renderer

- `katang-render` exposes an ordered `RenderFrame` containing `Clear` and `FillRect` commands.
- `RenderFrame::commands()` exposes an immutable command slice suitable for a host-side adapter.
- `CpuRenderer` implements `RenderBackend`, but that trait returns a CPU-owned `RenderedFrame` of RGBA pixels. It is a reference renderer, not a generic GPU surface contract.
- `RenderSize` represents physical pixel dimensions. Zero-sized targets are rejected by the CPU renderer.

### WebAssembly frame boundary

- `katang-wasm` accepts the browser-provided animation-frame timestamp and forwards it to `NativeRuntime`.
- The browser remains responsible for requesting/cancelling callbacks and mapping document visibility to suspend/resume.
- The crate forbids unsafe code and currently has no DOM, Canvas, WebGL, or WebGPU bindings.
- The timestamp/lifecycle adapter does not itself render or own a surface.

### Android GLES boundary

- The Android adapter owns its native window and EGL/GLES objects outside the shared workspace.
- Its host-testable `RendererLifecycle` models detached, ready, and suspended surfaces, non-zero dimensions, recreation, and a single in-flight submission.
- Resize, suspend, detach, and surface recreation are rejected while a submission remains in flight.
- The one-submission limit is an explicit backpressure policy for this backend.

### iOS Metal boundary

- The host owns the `CAMetalLayer`, view hierarchy, lifecycle, and drawable size.
- `MetalSurface` attaches the host layer to a Metal device and attempts to acquire a drawable without waiting indefinitely.
- Drawable acquisition may return `None`, including when the drawable size is zero or the drawable pool is temporarily exhausted.
- `present_and_commit` submits work, but GPU execution completion/failure is asynchronous and is not represented by the current shared renderer contract.

## Findings

1. **Do not implement Canvas or WebGPU through the existing `RenderBackend` trait.** Its return type is a CPU pixel buffer. Treating it as a generic surface API would couple browser/GPU output to CPU readback semantics.
2. **The existing draw-command slice is a viable minimal input boundary.** A Canvas 2D adapter can interpret the current commands without changing animation/runtime crates. The first adapter should support only commands with defined semantics and reject unsupported future commands explicitly.
3. **Surface lifecycle and frame scheduling must remain separate.** `BrowserRuntime` decides whether another animation frame is needed; the browser host owns callback registration and visibility events. A renderer should not create a second clock or scheduler.
4. **Resize must use physical backing-store pixels.** Browser glue must derive the backing dimensions from the canvas and device-pixel ratio, clamp/validate them, and avoid rendering to zero-sized targets. Logical CSS dimensions must not silently be treated as physical pixels.
5. **GPU completion cannot be assumed synchronous.** Android currently models one outstanding submission; iOS Metal can return from commit before GPU completion and may temporarily have no drawable. A future WebGPU backend must define its own bounded in-flight policy and device-loss recovery instead of inheriting CPU or native assumptions.
6. **WebGPU is optional.** Browser feature detection must happen at the host boundary. A Canvas 2D fallback is the practical baseline; WebGPU should be an optional backend selected only when the browser exposes the required API and device initialization succeeds.
7. **Device loss and context loss are backend lifecycle events.** A browser backend must stop submitting, release/recreate backend-owned resources, reconfigure the surface, and resume only after successful recovery. The shared animation runtime should remain platform-neutral.

## Recommended sequence

1. **Canvas 2D adapter (next implementation slice):** consume the existing `RenderFrame::commands()` from a browser-owned canvas context; support clear and filled rectangles; validate dimensions and finite geometry; keep DOM acquisition, resize observation, and `requestAnimationFrame` wiring in a minimal host boundary. Add host-testable command translation tests where possible.
2. **Browser surface lifecycle:** specify attach/resize/suspend/resume/detach and zero-size behavior independently of the frame clock. Keep browser event registration outside shared crates.
3. **Optional WebGPU capability probe:** add only after a real consumer exists. Detect API availability, adapter/device initialization failure, and device loss; fall back to Canvas 2D without failing the animation engine.
4. **Submission/backpressure policy:** define bounded frames in flight and completion handling for WebGPU based on actual browser API behavior. Do not reuse Android's one-frame rule without evidence.
5. **Browser integration tests:** test visibility transitions, resize/device-pixel-ratio changes, zero-sized surfaces, missing WebGPU, initialization failure, and device/context loss in a real browser environment.

## Explicit non-goals for this slice

- No shared GPU submission trait or cross-platform surface handle.
- No WebGPU availability guarantee.
- No browser UI framework.
- No duplicate frame clock or scheduler.
- No DOM/browser dependencies in `katang-core`, `katang-runtime`, or `katang-render`.
- No promise of blur, gradients, text, paths, or other drawing operations in Canvas until their rendering semantics are specified.

## Decision

Keep the existing public rendering and runtime APIs unchanged. The next code change should be a small Canvas 2D command adapter with explicit host ownership and fallback behavior. Defer WebGPU until the Canvas path and browser lifecycle contract are validated by a real consumer.

## Verification basis

This audit was prepared against the current `main` implementations of:

- `crates/katang-render/src/lib.rs`
- `crates/katang-runtime/src/lib.rs`
- `crates/katang-wasm/src/lib.rs`
- `platform/android/src/renderer_lifecycle.rs`
- `platform/ios/src/metal_surface.rs`
- `platform/ios/src/metal_submission.rs`

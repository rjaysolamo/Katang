# KATANG Android frame adapter

This package connects Android's native Choreographer frame callbacks to
KATANG's platform-neutral `NativeRuntime`. It is a separate Cargo workspace
under `platform/android`; it is deliberately not a member of the root
workspace, whose Rust lint policy forbids unsafe code.

## Platform requirements

- Android `minSdkVersion`: 29.
- Native thread: an Android `ALooper` thread (such as `android_main`).
- Frame API: `AChoreographer_postFrameCallback64`.
- Timestamp: signed 64-bit nanoseconds in Android's `CLOCK_MONOTONIC` time base.
- Rust: 1.85 or newer for this standalone package.

The 64-bit callback is required on 32-bit Android targets as well. The older
callback uses C `long`, which is 32-bit on 32-bit systems and can wrap.

## Callback ownership

Android's Choreographer API does not provide cancellation for an already
posted one-shot frame callback. The adapter therefore performs logical
cancellation: it removes the callback's registry token. If Android later
dispatches that callback, the trampoline finds no token and does nothing.

The callback registry owns one-shot closures by monotonically allocated
integer IDs. The ID is passed through NDK callback userdata but is never
dereferenced as a pointer. The C trampoline removes the closure before
invoking it, and catches Rust panics so unwinding cannot cross the C ABI.

The Choreographer handle is thread-bound. Create and operate the adapter on
the same Looper thread. Callback closures are dispatched on that thread and
must not block it. The callback type is Send because it is stored in a
process-wide synchronized registry.

## Minimal runtime integration

The host maps its NativeActivity lifecycle events to the adapter methods.
The host must continue polling Android events on the `android_main` thread.

```rust,ignore
use katang_android::AndroidFrameAdapter;
use katang_runtime::{FrameCallback, FrameStep};

struct AppFrames;

impl FrameCallback for AppFrames {
    fn on_frame(&mut self, step: FrameStep) -> bool {
        // Advance application-owned work using step.delta_nanos.
        let _ = step;
        false
    }
}

let mut frames = AndroidFrameAdapter::new(AppFrames)?;
frames.start()?;

// Map host lifecycle events:
// Started/resumed -> frames.resume()
// Paused          -> frames.suspend()
// Destroyed       -> frames.stop()
// For scheduled animations, use with_runtime_mut to access the runtime's
// callback and add work. That method requests one wake-up frame automatically
// when the runtime is running; subsequent scheduling follows FrameCallback.
# Ok::<(), Box<dyn std::error::Error>>(())
```

The adapter forwards the callback's 64-bit timestamp directly to
`FrameTimestamp::from_nanos`. It does not use wall-clock time, frame counts,
or a synthesized clock. The first frame after start/resume receives zero
delta through `NativeRuntime`.

## Safety boundary

All NDK calls and the C callback trampoline live in this package. The root
KATANG workspace remains unsafe-free. Each unsafe block documents the Android
thread, pointer, and callback-lifetime assumptions it relies on.

The adapter exposes lifecycle methods and a controlled mutable runtime
accessor. It does not own the NativeActivity event loop, input queue, window,
or rendering surface. Device-level validation remains separate from host CI.

## GLES renderer lifecycle foundation

The host-testable `RendererLifecycle` state machine defines the renderer's
surface transitions independently of EGL and GLES:

- Detached → Ready on attach with non-zero physical pixel dimensions.
- Ready ↔ Suspended without accepting submissions while suspended.
- Resize, suspend, and detach are rejected while a frame is outstanding.
- Exactly one `SubmissionId` may be in flight; a matching completion releases
  the slot. Stale completions are rejected.
- The lifecycle contract does not wait for GPU completion or schedule frames.
  The eventual GLES adapter must report completion asynchronously and preserve
  Choreographer timestamps unchanged.

The Android adapter now includes a Rust-only EGL/GLES 3 renderer. Its
`GlesRenderer::render_frame` method consumes the shared `RenderFrame`
contract, validates all rectangle geometry before issuing commands, preserves
command order, and presents once after the frame. The renderer currently
supports the shared clear and filled-rectangle commands.

The host-testable lifecycle state machine is wired into the EGL/GLES renderer.
The renderer supports resize, suspend/resume, and native-window replacement:
a replacement EGL window surface is created and made current before the old
surface and window reference are released. Surface replacement is rejected
while a frame submission is outstanding and preserves the suspended state.
The renderer still uses synchronous EGL buffer swapping; this is not an
asynchronous GPU-completion path and must not be treated as a validated
non-blocking Choreographer submission path. A reusable CPU/GPU parity suite
is available for device diagnostics; physical-device smoke testing remains
required before M10 is complete.

## GPU framebuffer readback diagnostics

The Android adapter provides `GlesRenderer::render_frame_with_readback`. It
executes a shared `RenderFrame`, reads the GLES back buffer with
`glReadPixels(GL_RGBA, GL_UNSIGNED_BYTE)`, converts OpenGL's bottom-left row
order to KATANG's top-left row order, then presents the frame. Returned pixels
use the same row-major `Pixel` representation as the CPU reference renderer.

This path is intentionally synchronous: `glReadPixels` can block until GPU
work completes. Use it for parity diagnostics and device validation only,
not inside a Choreographer callback or as evidence of asynchronous or
non-blocking submission. Compare GPU and CPU channels with a small documented
tolerance because GLES shader precision and framebuffer conversion can vary
by device. Physical-device parity validation remains required before M10
is complete.

## Native-window ownership boundary

The Android-only `NativeWindow` wrapper acquires one NDK reference to the
host-provided `ANativeWindow` and releases that reference exactly once when
the wrapper is dropped. The host keeps its own reference and remains
responsible for the NativeActivity lifecycle.

The wrapper is intentionally thread-bound. EGL surface creation and all
subsequent use will remain on the render thread that acquired the reference.
Dimensions are queried from Android in physical pixels and rejected when
non-positive. A surface pointer must be live when passed to the unsafe
acquisition boundary.

The GLES renderer accepts a newly acquired NativeWindow through
GlesRenderer::replace_window when Android reports a replacement native
surface. The host remains responsible for forwarding the correct lifecycle
event and acquiring the replacement window reference.


## CPU/GPU parity validation

The Android renderer exposes `GlesRenderer::run_parity_suite(tolerance)` for
explicit device diagnostics. It runs the same four deterministic frames
through the GLES renderer and the CPU reference renderer:

- fractional rectangle coverage;
- straight-alpha blending over an opaque background;
- clipping at the render-target bounds;
- pixel-center edge coverage.

Each returned `ParityResult` includes the scenario name, compared pixel
count, mismatched pixel count, and maximum absolute RGBA channel delta.
A result passes when `report.matches()` is true. The tolerance is an
inclusive per-channel difference in the range 0–255; start with a tolerance
of 1 and investigate any larger mismatch rather than silently widening it.

Run this suite on a real Android device with a current EGL/GLES context and a
render target of non-zero physical-pixel dimensions. The suite performs
synchronous `glReadPixels` for every case and must run from a dedicated
validation flow, never from a Choreographer callback. Host tests validate
fixture construction and comparison logic; they do not claim that a physical
GPU has passed parity. Record the device model, Android version, GLES vendor
and renderer strings, target dimensions, tolerance, and every case report
when performing device validation.

## Physical-device validation

For the step-by-step USB debugging, ADB connection, Android NDK setup, and
physical-device parity procedure, see [`DEVICE_VALIDATION.md`](DEVICE_VALIDATION.md).
The launchable Rust-only NativeActivity APK is in
[`validation-host/`](validation-host/); build and install instructions are in
[`validation-host/README.md`](validation-host/README.md).

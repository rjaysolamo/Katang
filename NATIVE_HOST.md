# Native host adapter contract

This document defines how a native platform adapter drives `katang-runtime`.
The adapter is deliberately thin: the platform owns its event loop, frame
callback registration, monotonic clock, and rendering surface. KATANG owns
animation lifecycle coordination and frame-demand decisions.

## Scope and compatibility

The contract uses the public Rust API in `katang-runtime`:

- `NativeRuntime<C>` owns runtime lifecycle and frame-demand state.
- `FrameCallback` receives accepted `FrameStep` values.
- `FrameTimestamp` carries host-supplied monotonic nanoseconds.
- `RuntimeError::NonMonotonicTimestamp` rejects a timestamp earlier than
  the previous accepted timestamp.

KATANG is currently pre-1.0. This is the native host integration contract for
the current Rust API, not a stable C ABI or a promise of permanent semver
compatibility. A future FFI boundary must be designed and versioned separately.

## Host responsibilities

A platform adapter must:

1. Use one monotonic clock source for every frame delivered to a runtime.
2. Convert that clock reading to nanoseconds without using wall-clock time.
3. Deliver callbacks serially to a given `NativeRuntime`; do not call it
   concurrently or re-enter it from a callback.
4. Schedule at most one outstanding native frame callback per runtime.
5. Schedule another callback only when `frame_requested()` or the return
   value from `on_frame()` is `true`.
6. Cancel any pending callback when the runtime is suspended or stopped. If
   the platform API cannot physically cancel a posted callback, invalidate its
   dispatch token so a late callback cannot invoke the runtime.
7. Call `request_frame()` after adding work while the runtime is running and
   the previous callback had gone idle.

The host must not synthesize timestamps from frame counts, wall-clock time,
or a different clock domain between callbacks.

## Lifecycle protocol

| Host event | Runtime operation | Host action |
| --- | --- | --- |
| Create adapter | `NativeRuntime::new(callback)` | Do not schedule a frame yet |
| Start | `start()` | Schedule one frame when `frame_requested()` is true |
| Frame callback | `on_frame(timestamp)` | Schedule one more frame only when it returns `Ok(true)` |
| Runtime becomes idle | No operation | Stop scheduling callbacks |
| New work while running | `request_frame()` | Schedule one frame if requested |
| App backgrounds | `suspend()` | Cancel or invalidate any pending callback |
| App foregrounds | `resume()` | Schedule one fresh frame when requested |
| Permanent teardown | `stop()` | Cancel or invalidate any pending callback; do not restart |

Repeated lifecycle calls are safe: starting an already-running runtime,
suspending a non-running runtime, and resuming a non-suspended runtime do not
create additional frame demand. `Stopped` is terminal.

## Delivering a frame

For each native frame callback:

1. Read the platform's monotonic clock.
2. Construct `FrameTimestamp::from_nanos(timestamp)`.
3. Call `NativeRuntime::on_frame(timestamp)`.
4. If the result is `Ok(true)`, request exactly one next callback.
5. If the result is `Ok(false)`, leave the runtime idle until new work is
   added or it is resumed.
6. If the result is `Err(RuntimeError::NonMonotonicTimestamp)`, do not invoke
   the animation callback again with that timestamp. Treat it as a clock-source
   or adapter error and retain the current pending-frame state; recover only
   after the host supplies a valid timestamp or the application deliberately
   resets the runtime lifecycle.

The first accepted frame after start or resume has a zero delta. Suspending
clears the previous timestamp, so time spent in the background is excluded.
The absolute timestamp still belongs to the host's monotonic clock domain;
only the delta is reset.

## Threading and rendering

The adapter should serialize lifecycle changes and frame delivery on the
platform's chosen runtime thread. KATANG does not create threads, timers,
windows, or platform callbacks. Rendering and GPU resource ownership remain
in the platform/rendering adapter and must not change animation timestamps or
scheduler semantics.

Platform-specific APIs such as Android frame callbacks or iOS display-link
callbacks belong in separate adapter crates or application integration code.
They must not become dependencies of `katang-runtime` or the shared engine.

The Android implementation lives in the separate Cargo workspace at
[`platform/android`](platform/android/README.md). Android Choreographer does
not expose cancellation for a posted one-shot callback; that adapter removes
the callback's dispatch token so late delivery is a no-op.

The iOS implementation lives in the separate Cargo workspace at
[`platform/ios`](platform/ios/README.md). It uses CADisplayLink on the main
run loop, forwards targetTimestamp as checked monotonic nanoseconds, pauses
when the runtime is idle or suspended, and invalidates the display link on
permanent stop.

## Validation checklist

Before shipping a platform adapter, verify that it:

- Uses a single monotonic nanosecond clock source.
- Never schedules duplicate outstanding frame callbacks.
- Stops scheduling after `Ok(false)`.
- Wakes the runtime after new work is added.
- Cancels or invalidates pending callbacks on suspend and stop.
- Requests a fresh frame on resume and excludes background time.
- Handles `NonMonotonicTimestamp` without calling animation code for the
  rejected frame.
- Serializes all access to one runtime instance.

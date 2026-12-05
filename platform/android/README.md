# KATANG Android frame adapter

This package is the Android-only edge for the KATANG native frame adapter. It
is a separate Cargo workspace under `platform/android`; it is deliberately
not a member of the root workspace, whose Rust lint policy forbids unsafe
code.

## Platform requirements

- Android `minSdkVersion`: 29.
- Native thread: an Android `ALooper` thread.
- Frame API: `AChoreographer_postFrameCallback64`.
- Timestamp: signed 64-bit nanoseconds in Android's `CLOCK_MONOTONIC` time base.
- Rust: 1.85 or newer for this standalone package.

The 64-bit callback is required on 32-bit Android targets as well. The older
callback uses C `long`, which is 32-bit on 32-bit systems and can wrap.

## Callback ownership

Android's Choreographer API does not provide cancellation for an already
posted one-shot frame callback. `Choreographer::cancel` therefore performs
logical cancellation: it removes the callback's registry token. If Android
later dispatches that callback, the trampoline finds no token and does
nothing.

The callback registry owns one-shot closures by monotonically allocated
integer IDs. The ID is passed through NDK callback userdata but is never
dereferenced as a pointer. The C trampoline removes the closure before
invoking it, and catches Rust panics so unwinding cannot cross the C ABI.

The Choreographer handle is thread-bound. Obtain it and post/cancel callbacks
on the same Looper thread. Callback closures must be Send because they are
stored in a process-wide synchronized registry; they execute on the
Choreographer thread and should not block.

## Minimal use

Call this from a thread where Android has attached an `ALooper` (for example,
the `android_main` thread provided by `android-activity`):

```rust,ignore
use katang_android::Choreographer;

let choreographer = Choreographer::current_thread()?;
let callback_id = choreographer.post_frame_callback(|frame_time_nanos| {
    // Convert the platform timestamp directly to FrameTimestamp::from_nanos
    // when connecting this callback to NativeRuntime.
    let _monotonic_timestamp = frame_time_nanos;
})?;

// When suspended or stopped, invalidate the callback token:
choreographer.cancel(callback_id)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Safety boundary

All NDK calls and the C callback trampoline live in this package. The root
KATANG workspace remains unsafe-free. Each unsafe block documents the Android
thread, pointer, and callback-lifetime assumptions it relies on.

This first adapter slice exposes the Choreographer callback primitive. The
next integration step wires it to `NativeRuntime` lifecycle and frame-demand
state, then adds Android-target CI validation. No device test is claimed by
this package alone.

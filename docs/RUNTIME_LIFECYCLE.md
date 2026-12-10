# Runtime lifecycle and frame-clock integration

The `katang-runtime` crate connects host-owned frame callbacks to KATANG's
platform-neutral animation scheduler. It does not create a window, event loop,
timer, thread, or platform callback. The host owns those facilities and supplies
timestamps from one monotonic clock.

## Choose the callback level

- Implement `FrameCallback` when the host needs to process a `FrameStep`
  directly, including its timestamp and elapsed nanoseconds.
- Use `ScheduledRuntime<T, F>` when the host wants KATANG's `Scheduler<T>`
  ticked automatically and needs a callback for each sampled animation frame.
- Wrap either callback in `NativeRuntime<C>` to coordinate start, suspend,
  resume, stop, and frame requests.

## Minimal host callback

A callback returns `true` when it needs another frame and `false` when it is
idle. The host should consult `frame_requested()` after lifecycle changes and
schedule a frame only when requested.

```rust
use katang_runtime::{FrameCallback, FrameStep, NativeRuntime, RuntimeError};
use katang_render::FrameTimestamp;

#[derive(Default)]
struct AppFrame {
    frames: usize,
}

impl FrameCallback for AppFrame {
    fn on_frame(&mut self, step: FrameStep) -> bool {
        self.frames += 1;
        // Use step.timestamp and step.delta_nanos to update host-owned state.
        let _ = step;
        self.frames < 3
    }
}

fn main() -> Result<(), RuntimeError> {
    let mut runtime = NativeRuntime::new(AppFrame::default());
    runtime.start();

    assert!(runtime.frame_requested());
    assert!(runtime.on_frame(FrameTimestamp::from_nanos(10_000_000))?);
    assert!(runtime.on_frame(FrameTimestamp::from_nanos(20_000_000))?);
    assert!(!runtime.on_frame(FrameTimestamp::from_nanos(30_000_000))?);

    Ok(())
}
```

The first accepted frame has a `delta_nanos` of zero. Later deltas are computed
from the previous accepted timestamp. A backwards timestamp returns
`RuntimeError::NonMonotonicTimestamp` and does not invoke the callback.

## Lifecycle and host scheduling

1. Construct `NativeRuntime` with a `FrameCallback`.
2. Call `start()`; the runtime enters `Running` and requests its first frame.
3. When the host delivers a frame, call `on_frame(timestamp)` with a
   `FrameTimestamp` from the same monotonic clock domain.
4. Schedule another host frame only when `on_frame` returns `Ok(true)` or
   `frame_requested()` is true.
5. Call `suspend()` when the host is backgrounded. It stops frame requests and
   discards the previous timestamp.
6. Call `resume()` when the host is active again. A fresh frame is requested;
   its delta starts at zero, so suspended wall time is excluded.
7. Call `stop()` when the runtime is permanently finished. A stopped runtime
   cannot be restarted.

Calling `on_frame` while the runtime is idle, suspended, stopped, or not
requesting a frame returns `Ok(false)` without invoking the callback.
`request_frame()` can request work added while the runtime is running; it has
no effect in other states.

## Driving the animation scheduler

`ScheduledRuntime<T, F>` implements `FrameCallback` for any
`T: AnimationDriver`. Its sample closure receives the stable
`AnimationHandle` and the frame value returned by the animation driver.

Use `scheduler_mut()` to add animations and control them with the scheduler's
typed handles. Call `request_frame()` on the outer `NativeRuntime` after
adding or starting work if the host is currently idle between frames. The
scheduled callback returns whether the scheduler still needs frames, including
while delayed animations are waiting to begin.

The runtime converts the host timestamp from nanoseconds to milliseconds for
the scheduler. Keep animation timestamps in that shared monotonic domain; do
not mix wall-clock time, timestamps from another clock, or values with a
different origin.

## Ownership boundaries

- The host owns event-loop integration, frame scheduling, background/foreground
  notifications, and the monotonic clock.
- `NativeRuntime` validates frame order and coordinates lifecycle state.
- `ScheduledRuntime` advances the scheduler and forwards sampled frames.
- Animation drivers own their animation-specific state and sampling behavior.
- Rendering, input collection, and applying sampled values remain host duties.

The runtime is platform-neutral. Platform adapters should translate native
lifecycle and frame callbacks into these APIs rather than adding platform
dependencies to this crate.

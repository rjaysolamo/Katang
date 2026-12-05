# KATANG iOS display-link adapter

This package connects Apple's CADisplayLink to KATANG's platform-neutral
NativeRuntime. It is a separate Cargo workspace under platform/ios and is not
a member of the root workspace.

## Platform requirements

- iOS deployment baseline for this adapter: iOS 13.0 or later.
- Native callback thread: the iOS main run loop.
- Frame source: QuartzCore CADisplayLink.
- Frame timestamp: CADisplayLink.targetTimestamp, converted from seconds to
  nanoseconds with finite, non-negative, and range validation.
- Rust: 1.85 or newer for this standalone package.
- Build tools: Xcode command-line tools and an Apple iOS target.

The adapter uses targetTimestamp because Apple documents it as the time at
which the upcoming frame is displayed. It does not use Date, wall-clock time,
or a synthetic frame counter.

## Lifecycle

Create the adapter on the main thread. It registers one paused display link
with the main run loop in common modes.

Map host lifecycle events as follows:

| Host event | Adapter call |
| --- | --- |
| App becomes active | start() or resume() |
| App enters background | suspend() |
| Permanent teardown | stop() |
| New animation work | with_runtime_mut(...) or request_frame() |

The display link pauses when NativeRuntime reports no further frame demand.
Adding work while running requests one wake-up frame. The runtime callback
decides whether another display refresh is required.

Suspending pauses the display link and clears the runtime's previous
timestamp. The first accepted frame after resume therefore has zero delta.
Stopping invalidates the display link; it cannot be restarted.

## Minimal use

The adapter owns the native display link and runtime callback. The host still
owns UIKit application lifecycle and rendering.

```rust,ignore
use katang_ios::IosFrameAdapter;
use katang_runtime::{FrameCallback, FrameStep};

struct AppFrames;

impl FrameCallback for AppFrames {
    fn on_frame(&mut self, step: FrameStep) -> bool {
        // Advance application-owned work using step.delta_nanos.
        let _ = step;
        false
    }
}

let mut frames = IosFrameAdapter::new(AppFrames)?;
frames.start()?;

// On application lifecycle events:
// active      -> frames.resume()
// background  -> frames.suspend()
// teardown    -> frames.stop()
# Ok::<(), Box<dyn std::error::Error>>(())
```

Use with_runtime_mut to add or start scheduled animations. That method requests
one wake-up frame when the runtime is running; subsequent frame demand is
controlled by FrameCallback.

## Safety and ownership boundary

The Objective-C shim owns the CADisplayLink target. It retains the target for
the lifetime of the display link, invalidates it before releasing the Rust
callback context, and dispatches callbacks only on the main run loop.

The Rust adapter is deliberately !Send and !Sync. Create, use, and drop it on
the main thread. The boxed runtime state remains at a stable address until
the display link is invalidated and destroyed. Unsafe FFI is confined to this
package; the root KATANG workspace remains unsafe_code = forbid.

The adapter does not own UIKit lifecycle, views, input, Metal rendering, or a
public C ABI. No physical-device test is claimed by cross-compilation CI.

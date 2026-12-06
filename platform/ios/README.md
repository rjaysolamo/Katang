# KATANG iOS display-link adapter

This package connects Apple's CADisplayLink to KATANG's platform-neutral
NativeRuntime. The adapter implementation is Rust-only and lives in this
separate Cargo workspace under platform/ios.

## Platform requirements

- iOS deployment baseline for this adapter: iOS 13.0 or later.
- Native callback thread: the iOS main run loop.
- Frame source: QuartzCore CADisplayLink through the objc2 Rust bindings.
- Frame timestamp: CADisplayLink.targetTimestamp, converted from seconds to
  nanoseconds with finite, non-negative, and range validation.
- Rust: 1.85 or newer for this standalone package.
- Build tools: Xcode command-line tools and an Apple iOS target.

The adapter uses targetTimestamp because Apple documents it as the time
at which the upcoming frame is displayed. It does not use Date, wall-clock
time, or a synthetic frame counter.

## Lifecycle

Create the adapter on the main thread. It registers one paused display link
with the main run loop in common modes.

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

The Objective-C runtime target class and CADisplayLink calls are declared and
implemented in Rust through objc2, objc2-foundation, and objc2-quartz-core.
There are no Objective-C, Swift, C, or C++ source files and no build-script
compiler step.

The Rust adapter retains both the callback target and CADisplayLink. The
target clears its callback and context before invalidation, and the adapter
keeps its boxed callback state alive until Drop has invalidated the display
link. The adapter is deliberately !Send and !Sync. Create, use, and drop it
on the main thread.

Unsafe runtime interaction is confined to this package; the root KATANG
workspace remains unsafe_code = forbid. The adapter does not own UIKit
lifecycle, views, input, Metal rendering, or a public C ABI. No physical-device
test is claimed by cross-compilation CI.


## Metal GPU readback diagnostics

The iOS Metal backend exposes `metal_readback::readback_bgra8` for
validation-only GPU readback. It copies a private BGRA8 texture into a shared
staging texture, waits for GPU completion, and returns row-major
`katang_render::Pixel` values in logical RGBA channel order.

Use `metal_readback::validate_frame` to run one fixture through both
backends. Supply the Metal device, an uncommitted command buffer, pipeline,
`RenderFrame`, matching `MetalCompositingTargets`, and an acquired drawable.
The helper prepares and encodes the Metal frame, renders the same input through
`CpuRenderer`, reads back the final offscreen target, and returns all
byte-level differences as `PixelMismatch` values with pixel coordinates.

The helper appends a staging blit to the supplied command buffer, commits it,
and blocks until completion. It is deliberately synchronous and must not be
used in the normal frame loop. The caller must not commit the command buffer
before calling it, and must retain the compositing targets until the call
returns. Call it once for each deterministic fixture. A real iPhone or iPad is
required to execute this path; host tests only validate comparison/reporting,
not Metal output.

Issue #69 remains open until the deterministic fixtures have been run and
byte-for-byte results have been recorded on Apple hardware.


The composited-frame encoder validates the acquired drawable before encoding:
its texture must match the offscreen target dimensions and use
`MTLPixelFormat::BGRA8Unorm`. A mismatch is returned as a typed
`MetalEncoderError` before any frame commands are encoded.

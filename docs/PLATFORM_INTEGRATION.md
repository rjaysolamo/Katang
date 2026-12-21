# Platform integration guide

KATANG keeps animation time and lifecycle coordination in platform-neutral Rust
crates. Native adapters translate host callbacks and lifecycle events into
those contracts; they do not take ownership of the application's event loop,
views, or rendering policy.

This guide is an entry point to the integration instructions for platforms
that are implemented today. It intentionally does not describe desktop or
browser integrations as supported native adapters.

## Shared runtime contract

Start with:

- [Native host adapter contract](../NATIVE_HOST.md) for callback scheduling,
  monotonic timestamps, cancellation, frame demand, and lifecycle rules.
- [Runtime lifecycle guide](RUNTIME_LIFECYCLE.md) for `NativeRuntime`,
  `FrameCallback`, and `ScheduledRuntime` usage.
- [Crate API guide](CRATE_API_GUIDE.md) for crate responsibilities and
  platform boundaries.

The host must use one monotonic clock domain for a runtime, deliver callbacks
serially, and schedule at most one outstanding frame callback. The first
accepted frame after start or resume has zero delta. KATANG does not create a
clock, event loop, window, or background timer.

## Android

**Implementation:** [Android frame and GLES adapter](../platform/android/README.md)

**Physical-device procedure:** [Android device validation](../platform/android/DEVICE_VALIDATION.md)

**Runnable diagnostic host:** [Android validation-host README](../platform/android/validation-host/README.md)

Requirements and ownership:

- Android API 29 or later; Rust 1.85 or later.
- Run the adapter on the Android `ALooper` thread.
- The adapter uses `AChoreographer_postFrameCallback64` and forwards its
  monotonic nanosecond timestamp unchanged.
- Map host start/resume, pause, and destruction to the adapter's lifecycle
  methods. Android does not cancel an already-posted one-shot callback, so
  the adapter invalidates its dispatch token to make late delivery a no-op.
- The host owns the `NativeActivity`, input queue, and native window lifecycle.
  The GLES renderer and EGL context remain on their owning thread.
- The diagnostic parity path uses synchronous framebuffer readback. Run it
  only from an explicit diagnostic action, never from a Choreographer callback.

From the repository root, the adapter's host-independent tests and Android
cross-check can be run with:

```sh
cargo test --manifest-path platform/android/Cargo.toml
cargo check --manifest-path platform/android/Cargo.toml --target aarch64-linux-android
```

The launchable validation APK has its own instructions in the validation-host
guide. A successful compile, host test, or APK build is not evidence that a
physical GLES implementation passes pixel parity. See [issue #108](https://github.com/rjaysolamo/Katang/issues/108)
for the remaining device-only validation.

## iOS

**Implementation:** [iOS display-link and Metal adapter](../platform/ios/README.md)

**Metal renderer details:** [Metal renderer guide](../platform/ios/METAL_RENDERER.md)

**Alpha and pixel contract:** [Metal alpha-compositing contract](../platform/ios/ALPHA_COMPOSITING.md)

**Physical-device procedure:** [iOS Metal device validation](../platform/ios/DEVICE_VALIDATION.md)

Requirements and ownership:

- iOS 13.0 or later; Rust 1.85 or later.
- Create, use, and drop `IosFrameAdapter` on the iOS main run loop thread.
- The adapter uses `CADisplayLink.targetTimestamp`, converts it to checked
  monotonic nanoseconds, and pauses when the runtime has no frame demand.
- Map application activation/background/teardown to start or resume, suspend,
  and stop. Stopping invalidates the display link and is terminal.
- The application owns UIKit views, `CAMetalLayer`, layout, display scale,
  and view lifecycle. The Metal backend owns its retained device, queue,
  pipelines, and resources. Serialize backend state transitions.
- Set the layer's drawable size in physical pixels. An unavailable drawable is
  backpressure, not a reason to synthesize a frame timestamp.
- Metal readback and fixture validation wait synchronously for GPU completion;
  they are diagnostic operations, not production frame-loop work.

The iOS adapter is a separate Cargo workspace. On an Apple development host,
run its host tests and target check with:

```sh
cargo test --manifest-path platform/ios/Cargo.toml
cargo check --manifest-path platform/ios/Cargo.toml --target aarch64-apple-ios
```

Cross-compilation and host-side comparison tests do not prove physical Metal
parity. Run the eight-fixture validation procedure on Apple hardware and record
device, OS, build, and per-fixture results. See [issue #109](https://github.com/rjaysolamo/Katang/issues/109).

## Validation boundaries

| Evidence | What it establishes | What it does not establish |
| --- | --- | --- |
| Shared workspace tests | Platform-neutral behavior and deterministic contracts | Native API or GPU correctness |
| Android/iOS host tests | Host-independent adapter and lifecycle logic | Physical-device rendering |
| Android/iOS target checks | Native target compilation | Runtime behavior on a device |
| Browser integration tests | The implemented WebAssembly/Canvas host path | Native mobile GPU parity |
| Physical-device fixture run | Measured output for the recorded device/build | Universal parity across all devices |

Do not mark hardware validation complete from CI cross-compilation, emulator
output, or host tests alone. Keep failures and device-specific differences
attached to the corresponding validation issue.

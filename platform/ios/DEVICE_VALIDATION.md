# iOS Metal physical-device validation

This procedure is for the synchronous Metal/CPU parity runner in
`platform/ios`. It is a diagnostic-only path: it waits for GPU completion
and must not run from the production CADisplayLink frame callback.

A physical iPhone or iPad and a host application that owns a `UIView` and
`CAMetalLayer` are required. The repository contains the Rust adapter and
fixture runner, but it does not contain a standalone iOS application or an
automated simulator/device runner. Do not treat an Apple-target compile or
host-side unit test as a completed GPU validation.

## Prerequisites

- A Mac with Xcode and its command-line tools installed.
- A physical iPhone or iPad that supports Metal, connected to the Mac.
- A host application capable of linking the `katang-ios` crate for
  `aarch64-apple-ios`.
- Rust 1.85 or newer and the `aarch64-apple-ios` target.
- A diagnostic screen/action in the host app that can run the fixture suite
  while the host-owned Metal layer is attached and configured.

Keep the host application, view hierarchy, and `CAMetalLayer` ownership in
the application. KATANG does not create a UIKit view or manage application
lifecycle.

## 1. Verify the Rust adapter on the Mac

From the repository root:

```sh
rustup target add aarch64-apple-ios
cargo fmt --manifest-path platform/ios/Cargo.toml -- --check
cargo test --manifest-path platform/ios/Cargo.toml
cargo check --manifest-path platform/ios/Cargo.toml --target aarch64-apple-ios
cargo clippy --manifest-path platform/ios/Cargo.toml --target aarch64-apple-ios -- -D warnings
```

These commands validate formatting, host-independent tests, and compilation
for the iOS target. They do not execute Metal shaders on a device.

## 2. Prepare the host-owned layer

In the host app:

1. Create and install a `CAMetalLayer` in the view hierarchy.
2. Set its `drawableSize` to the exact render-target dimensions in physical
   pixels. Recalculate it when the view bounds or display scale changes.
3. Keep the layer and renderer operations on one serialized execution context.
4. Do not run the diagnostic while another renderer operation is using the
   same context, surface, drawable, or target resources.

The Rust API attaches the retained host layer to a Metal context and configures
the initial BGRA8 target contract:

```rust,ignore
use katang_ios::metal_context::MetalContext;
use katang_ios::metal_pipeline::MetalPipeline;
use katang_ios::metal_surface::MetalSurface;

// retained_layer is the host-owned CAMetalLayer retained for this attachment.
let context = MetalContext::new()?;
let pipeline = MetalPipeline::new(context.device())?;
let surface = MetalSurface::attach(retained_layer, &context);
```

The host remains responsible for setting the layer's physical-pixel
`drawableSize`. Confirm that the drawable dimensions match the `RenderSize`
passed to the fixture runner. The surface uses BGRA8Unorm and enables
framebuffer access for the composited blit path.

## 3. Run the eight deterministic fixtures

Call the runner from an explicit diagnostic action after the layer is attached
and has a non-zero drawable size. Do not call it from `CADisplayLink`, a
frame callback, or an animation hot path.

```rust,ignore
use katang_ios::metal_fixture_runner::run_compositing_fixtures;
use katang_render::RenderSize;

let size = RenderSize::new(320, 240);
let results = run_compositing_fixtures(&context, &pipeline, &surface, size)?;

for result in &results {
    println!(
        "fixture={} pass={} mismatches={}",
        result.name,
        result.passed(),
        result.mismatches.len(),
    );

    for mismatch in &result.mismatches {
        println!(
            "fixture={} pixel=({}, {}) index={} expected={:?} actual={:?}",
            result.name,
            mismatch.x,
            mismatch.y,
            mismatch.index,
            mismatch.expected,
            mismatch.actual,
        );
    }
}
```

Use a render size that is supported by the host layer and practical for
synchronous readback. The sample dimensions are illustrative; they are not a
required benchmark size. The runner acquires a fresh drawable, target pair,
and command buffer for each case and waits for the readback before continuing.

The eight fixture identifiers are:

- `transparent-over-transparent`
- `translucent-over-transparent`
- `translucent-over-translucent`
- `opaque-over-translucent`
- `repeated-translucent-fills`
- `clear-between-fills`
- `zero-alpha-output`
- `low-alpha-rounding-boundary`

A returned fixture with a non-empty `mismatches` list is a completed parity
failure. A `MetalFixtureRunnerError` means the fixture could not be executed
or read back; it is not a passing result. Do not suppress mismatches or
reinterpret a runner error as a skipped pass.

## 4. Capture the device and build context

Attach the following metadata to the validation report:

- Device model/name and hardware identifier, as available from the device
  information in Xcode or the host app.
- iOS version and build number.
- KATANG Git commit SHA used to build the host app.
- Host app build/configuration and Rust toolchain version.
- Physical-pixel render target width and height.
- All eight fixture names and pass/fail results.
- Mismatch count and representative coordinates, expected pixels, and actual
  pixels for every failing fixture.
- Any drawable acquisition, shader compilation, command-buffer, or readback
  error.

Preserve the complete diagnostic log. If a fixture fails, keep the original
output and investigate channel order, shader arithmetic, pixel coverage,
drawable size/format, and resource lifetime. Do not change the fixture data or
weaken the comparison to make a failing device pass.

## 5. Completion criteria

A device run is complete only when all eight fixtures return successfully and
every result has an empty mismatch list. Record the report on
[issue #109](https://github.com/rjaysolamo/Katang/issues/109).

A successful run proves exact output parity only for the recorded device,
iOS version, build, and render size. It does not establish parity for every
Apple GPU or iOS release. Keep issue #109 open until real hardware results
have been captured and reviewed.

## Safety and runtime boundaries

- Run the fixture suite only from an explicit diagnostic path.
- Do not call synchronous readback from the production frame loop.
- Serialize access to the Metal context, surface, pipeline, and target
  resources.
- Keep the host layer and drawable alive for the full operation.
- Do not resize, detach, or release resources while the fixture command buffer
  is using them.
- Keep animation timestamps host-supplied; a rendering failure must not
  synthesize or advance the animation clock.

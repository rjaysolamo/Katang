# iOS Metal renderer contract

This document defines the first Metal backend boundary for KATANG. The
existing `IosFrameAdapter` remains responsible only for host-driven animation
timestamps. Rendering is a separate operation and must not be called from
inside the CADisplayLink callback unless the host explicitly schedules it on
the renderer's owning thread.

## Current state

- `platform/ios` provides a Rust `CADisplayLink` adapter.
- `katang-render` provides ordered `RenderFrame` commands and a deterministic
  CPU reference renderer.
- The iOS Metal context owns a device and command queue, the surface attaches
  a host-owned `CAMetalLayer`, drawable acquisition is available, and a
  clear-only drawable can be ended, presented, and submitted.
- `metal.rs` validates commands, preserves their order, quantizes colors
  using the CPU renderer's conversion, and prepares host-testable rectangle
  vertices in Metal clip space.
- The Metal shader pipeline provides replacement and straight-alpha
  compositing fragment paths. `encode_rectangle` binds packed rectangle
  vertices and records a triangle draw.
- `encode_prepared_frame` walks prepared commands in source order using the
  replacement path. `encode_composited_frame` uses two offscreen textures to
  preserve ordered source-over operations without a texture feedback loop.
- CPU/GPU pixel parity is not yet verified; Apple-device readback fixtures
  remain required.
- The shared workspace remains platform-independent and forbids unsafe code.

## Metal binding configuration

The Metal backend uses `objc2-metal = 0.3.2` with default features disabled.
The selected features include `std`, `MTLDevice`, `MTLCommandQueue`,
`MTLCommandBuffer`, `MTLCommandEncoder`, `MTLDrawable`,
`MTLRenderCommandEncoder`, `MTLRenderPass`, `MTLResource`,
`MTLTexture`, `MTLPixelFormat`, and `MTLAllocation`. This keeps the
binding crate's broad default API surface disabled while enabling the
specific interfaces used by the current backend.

The `MetalContext` in `metal_context.rs` owns retained references to the
system default `MTLDevice` and its `MTLCommandQueue`. Initialization returns
a typed error if either object is unavailable. It can create a retained
`MTLCommandBuffer`; allocation failure is also a typed error. Creating a
command buffer does not encode or submit work. Callers must release unused
uncommitted buffers promptly and serialize renderer operations.

## Ownership

The iOS host owns the `UIView`, its `CAMetalLayer`, view lifecycle, layout,
display scale, and decisions to attach or detach the renderer.

The Metal backend owns the retained Metal device, command queue, compiled
render pipeline, and any buffers or other resources it creates. It may retain
the supplied layer for the duration of attachment, but it must not own or
manipulate UIKit view lifecycle.

The backend must be created, used, resized, detached, and dropped on a
documented serialized execution context. Metal objects may be reference-counted
by the platform, but that does not remove the need to serialize backend state
transitions.

## Host layer attachment

The host creates and installs the `CAMetalLayer` in its view hierarchy, then
passes a retained layer to `MetalSurface::attach`. The Rust surface binds the
layer to the context's retained `MTLDevice`, selects
`MTLPixelFormatBGRA8Unorm`, and disables `framebufferOnly` because the composited frame path blits the final
texture into the drawable.

The host remains responsible for setting and updating `drawableSize` in
physical pixels as layout and display scale change. A zero-sized layer is not
treated as an attachment failure. `MetalSurface::acquire_drawable` attempts
to obtain the next retained `CAMetalDrawable` and returns `None` when the
layer cannot currently provide one. Attachment enables
`allowsNextDrawableTimeout` so acquisition is bounded rather than waiting
indefinitely. Call it only when ready to render, avoid retry loops, and release
the drawable promptly after its GPU work completes.

## Command-buffer lifecycle

`MetalContext::create_command_buffer` requests a retained command buffer from
the context's command queue. It returns a typed error if Metal cannot allocate
one. The returned buffer is not committed or submitted by this API. The encoder
and submission APIs described below define how a drawable and command buffer
are paired and submitted. Do not retain unused uncommitted buffers across
frames.

## Encoder completion and frame submission

`metal_submission.rs` provides the final operations for the initial
clear-only frame path:

1. Pass the retained render encoder to `end_render_encoding`. This calls
   Metal's infallible `endEncoding` operation and consumes that retained
   handle.
2. Pass the retained command buffer and drawable to
   `present_and_commit`. It registers `presentDrawable:` on the command
   buffer and then calls `commit`.

The submission function consumes both retained handles. This makes the
intended path single-use when callers keep one ownership token; callers must
not submit the same command buffer through a separately cloned retained
handle. All encoders for a command buffer must be ended before presentation
and commit. Do not call `commit` a second time.

These APIs do not wait for GPU completion and do not claim that the frame has
already appeared on screen when `commit` returns. Metal execution failures
occur asynchronously and require a later completion/status-observation slice.
The drawable is passed to Metal's presentation request before the command
buffer is committed. The host must continue to serialize renderer operations
and retain any other resources referenced by encoded commands for their
required GPU lifetime.

`endEncoding`, `presentDrawable:`, and `commit` do not return allocation
results, so the submission API deliberately has no fabricated error variants.

## Initial shader library and render pipeline

`metal_pipeline.rs` compiles a small Metal Shading Language source string at
runtime and creates a retained render pipeline state for
`MTLPixelFormatBGRA8Unorm`. It reports typed errors for shader compilation,
missing vertex/fragment functions, and pipeline creation failure.

The vertex function reads packed position/color records from vertex buffer
index zero. The Rust `MetalVertex` record uses a C-compatible layout matching
the shader's packed float fields. The replacement fragment function returns
the interpolated vertex color. A second fragment function reads the previous
BGRA8 target and applies the CPU renderer's integer straight-alpha arithmetic.
Both pipelines disable fixed-function blending. `MetalPipeline` owns both
pipeline states; the library and function objects need not be retained after
pipeline creation succeeds.

## Prepared commands and rectangle geometry

`metal.rs` validates the complete frame before preparing any commands. It
preserves the original `Clear` / `FillRect` sequence and quantizes each color
through `Pixel::from_color`, matching the CPU renderer's 8-bit conversion.

`MetalRectVertices::new` converts a validated rectangle from top-left-origin
physical-pixel coordinates to Metal clip space. X maps from `[0, width]` to
`[-1, 1]`; Y maps from `[0, height]` to `[1, -1]`. The rectangle is emitted
as six triangle-list vertices, each carrying normalized straight-alpha RGBA.

`encode_rectangle` binds one six-vertex prepared rectangle and records a
triangle-list draw call. This is a low-level encoding primitive. `encode_prepared_frame` now walks
all prepared commands in source order and uses a full-target rectangle draw
for each clear command. Source-over blending and CPU/GPU parity still require
implementation and comparison against the CPU reference.

## Rectangle draw encoding

`metal_encoder.rs` exposes `encode_rectangle`, which sets the rectangle
pipeline, copies the six packed vertices with Metal's small-data
`setVertexBytes:length:atIndex:` path, and records one triangle-list draw.
The vertex payload is copied by Metal during the call and is smaller than
4 KiB. The caller still owns the encoder and must end it before submission.

`encode_prepared_frame` translates every `PreparedCommand` in order using the
replacement pipeline. A `Clear` becomes a full-target rectangle draw, so
clears between fill commands replace the prior target contents. This lower-
level path does not source-over composite translucent fills. Callers requiring
the straight-alpha path must use `encode_composited_frame`.

## Ping-pong compositing encoder

`encode_composited_frame` records the ordered straight-alpha path using
`MetalCompositingTargets`. It clears the source texture to transparent at
the beginning of each frame. A `Clear` command clears the other texture to the
quantized command color and swaps target roles. A `FillRect` command first
blits the full source image into the destination, then opens a load-preserving
render pass. Its fragment shader samples only the source texture while the
destination texture is bound for rendering. The roles swap only after the
render pass has ended.

After the final command, the current source texture is blitted to the drawable.
For this operation, `MetalSurface` configures `CAMetalLayer.framebufferOnly`
to `false`. The drawable and both offscreen textures must remain alive until
the command buffer completes. Keep only one such frame in flight until a
completion-controlled resource owner is introduced.

This encoder establishes command ordering and avoids a texture feedback
loop, but it is not proof of CPU/GPU output parity. BGRA read/write channel
semantics, Metal raster coverage at fractional rectangle edges, and device
shader behavior still require deterministic readback tests on Apple hardware.
Do not close Issue #69 based on compilation alone.

## Coordinate and pixel contract

- Target dimensions are physical pixels.
- Geometry uses a top-left origin with positive X to the right and positive Y
  downward, matching the CPU reference renderer.
- Rectangle coverage follows the CPU renderer's pixel-center, half-open rule.
- The initial target format is 8-bit RGBA with an explicitly documented alpha
  convention.
- Color conversion and blending behavior must be compared with the CPU
  reference renderer; do not assume that Metal's render-target blend behavior
  automatically matches the CPU oracle.

The implementation must choose and document the precise Metal pixel format,
color-space behavior, and blend factors before claiming parity.

## Drawable lifecycle and backpressure

The host supplies a valid, non-zero-sized `CAMetalLayer`. The backend must
handle an unavailable drawable as recoverable backpressure, not as a fatal
animation-runtime error.

- Acquire a drawable only when ready to encode and submit a frame.
- Never build an unbounded queue of stale frames.
- Keep the initial in-flight submission limit at one until a different limit
  is measured and justified.
- Retain command resources until the command buffer completes.
- Do not resize or release resources still referenced by in-flight work.
- On detach, stop new submissions and safely release backend-owned resources.
- A failed or skipped render must not alter host-supplied animation timestamps.

## Error boundary

The public backend API should distinguish at least:

- Invalid or detached layer.
- Zero-sized drawable target.
- Metal device or command queue unavailable.
- Command-buffer allocation failure.
- Pipeline or resource creation failure.
- Drawable unavailable/backpressure.
- Command encoding failure.
- Command submission failure.

Use typed errors. Do not panic, unwrap, or silently report a frame as presented
when it was not submitted.

## Validation sequence

1. Host-side tests for command validation, coordinate conversion, and geometry
   preparation.
2. Apple-target compilation and Clippy checks.
3. Simulator/device smoke tests for layer attachment, clear, rectangle drawing,
   resize, background/foreground, and teardown.
4. Compare supported output against `CpuRenderer` using deterministic fixtures
   for fractional coverage, alpha blending, clipping, and pixel-edge coverage.
5. Record device/OS/build context and measured per-case differences.

Cross-compilation and host tests are not physical-device Metal validation.

## Implementation boundaries

- Keep Metal and Objective-C runtime bindings inside `platform/ios`.
- Do not add Metal dependencies to `katang-core`, `katang-runtime`, or
  `katang-render`.
- Do not add Swift, Objective-C, C, or C++ source files or native shims.
- Keep `IosFrameAdapter` and the renderer as separate responsibilities.
- Do not introduce a generic asynchronous GPU abstraction into the shared API
  until a concrete second backend demonstrates the need.

## Drawable-backed render encoder

`metal_encoder.rs` creates a render-pass descriptor for a caller-supplied
`CAMetalDrawable` and a caller-supplied `MTLCommandBuffer`. Color attachment
zero targets the drawable's texture. The pass explicitly uses
`MTLLoadActionClear` and `MTLStoreActionStore`, with an opaque-black clear
color (0, 0, 0, 1).

`create_clear_encoder` returns a retained `MTLRenderCommandEncoder` or a
typed `MetalEncoderError::EncoderUnavailable`. The command buffer and drawable
remain owned by the caller. The caller must end the returned encoder before
committing the command buffer and must keep the drawable alive through
submission and presentation. This API does not encode draw calls, end the
encoder, commit the command buffer, or present the drawable.

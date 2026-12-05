# Native rendering host contract

This document defines the boundary between KATANG's platform-neutral render
commands and a native rendering backend. It complements
[`NATIVE_HOST.md`](NATIVE_HOST.md), which defines frame timing and runtime
lifecycle. A rendering backend consumes completed render data; it does not
own animation clocks or decide whether another animation frame is needed.

## Current foundation

The current `katang-render` API provides:

- `RenderFrame`: an ordered collection of backend-independent draw commands.
- `DrawCommand`: renderer-neutral operations such as clear and fill rectangle.
- `RenderSize`: pixel dimensions for a render target.
- `RenderBackend`: the synchronous reference contract.
- `CpuRenderer`: a deterministic software implementation and correctness oracle.

The existing `RenderBackend::render` API is synchronous and returns a borrowed
CPU `RenderedFrame`. It is not, by itself, an asynchronous GPU submission
interface. A future GPU API must be designed explicitly rather than pretending
that GPU completion is synchronous.

## Ownership boundaries

The application/host owns:

- The native window, view, layer, or surface and its lifecycle notifications.
- The decision to attach or detach a renderer from a native surface.
- The application background/foreground policy.
- The chosen display scale and any host-specific presentation configuration.

A platform rendering backend owns:

- Its graphics device/context and command submission objects.
- Native surface bindings and swapchain/drawable acquisition.
- GPU buffers, textures, pipelines, and synchronization primitives it creates.
- In-flight frame resources until the GPU or presentation system releases them.

The shared KATANG crates own renderer-independent animation and draw data.
They must not own native windows, platform event loops, GPU handles, or
platform-specific synchronization objects.

Native API calls and any required unsafe FFI stay inside a separate platform
backend crate. Keep `katang-core`, `katang-runtime`, and `katang-render`
platform-independent and `unsafe_code = "forbid"`.

## Surface lifecycle

A native backend should expose an explicit lifecycle equivalent to:

| Host event | Backend responsibility |
| --- | --- |
| Create/attach | Validate the native surface and create backend-owned surface resources. |
| Resize | Re-query drawable pixel dimensions and recreate size-dependent resources safely. |
| Suspend/background | Stop acquiring new drawables and stop submitting frames to an unavailable surface. |
| Resume/foreground | Revalidate the surface and recreate invalidated resources before submission. |
| Detach/destroy | Stop submissions, release surface-bound resources, then release device/context resources owned by the backend. |

A zero-sized or temporarily unavailable surface is not a valid render target.
Treat it as a recoverable surface state, not as a reason to corrupt runtime
animation time. A surface may be destroyed and recreated while the animation
runtime remains alive; the host decides whether the runtime should also be
suspended.

Resize must not mutate a frame already submitted to the GPU. Resources used by
in-flight work remain alive until their completion or release signal.

## Frame submission and backpressure

The host drives animation using the monotonic clock contract in
[`NATIVE_HOST.md`](NATIVE_HOST.md). The renderer receives the resulting
render data separately.

A native backend must:

1. Acquire a drawable or render target only when it is ready to submit work.
2. Avoid unbounded frame queues. Keep a bounded number of frames in flight;
   the initial implementation should prefer one outstanding submission unless
   the platform backend documents and validates a different limit.
3. Apply backpressure when no drawable or in-flight slot is available. Do not
   accumulate stale animation frames for later presentation.
4. Associate submitted resources with the submission that uses them and retain
   them until completion.
5. Release or recycle resources only after the relevant GPU/presentation
   completion signal.
6. Report acquisition, encoding, submission, and presentation failures through
   a typed backend error. Do not silently treat a failed submission as a
   successfully presented frame.

When a frame is dropped because the surface is unavailable or the backend is
under backpressure, the next animation timestamp still comes from the host's
monotonic clock. Do not rewind, synthesize, or modify runtime timestamps to
compensate for rendering delays.

The renderer may skip presenting an obsolete frame rather than queueing it.
Animation progression and presentation cadence are related but distinct:
the runtime owns progression; the backend owns resource and presentation
constraints.

## Geometry, scale, and pixel representation

- `RenderSize` is expressed in physical target pixels.
- The host supplies logical dimensions and display scale when converting
  layout geometry into render-target dimensions.
- The backend must document its coordinate origin, axis direction, and
  pixel-center/rasterization rules.
- Pixel format, channel order, color space, transfer function, and alpha mode
  must be explicit at the backend boundary.
- Conversion from KATANG's normalized visual colors to a native format belongs
  in the backend, not in animation or scheduler code.
- Alpha handling must be documented as straight or premultiplied at every
  boundary; do not blend data under an unstated alpha convention.

The CPU reference renderer remains the behavioral oracle for the commands it
supports. Native backends should add parity tests for supported commands and
explicitly document any platform-specific precision differences.

## Errors and recovery

Backend errors should distinguish at least:

- Invalid or unavailable surface.
- Unsupported render configuration.
- Resource allocation failure.
- Drawable acquisition or backpressure.
- Command encoding or submission failure.
- Device/context loss where the platform exposes it.

Recoverable surface and device failures must not silently stop the animation
runtime. The host decides whether to retry, recreate the backend, suspend the
runtime, or report a fatal application error. Resource destruction must remain
safe if initialization fails partway through.

## Validation requirements

Before a native backend is considered usable, verify:

- Create, resize, suspend, resume, and destroy behavior.
- No submission occurs against a detached or zero-sized surface.
- In-flight resource lifetime is correct under resize and teardown.
- Backpressure never creates an unbounded queue.
- A slow or unavailable renderer does not change host monotonic timestamps.
- Supported commands match CPU reference output within documented tolerances.
- Device/context loss and allocation failures return typed errors.
- Platform-specific unsafe code is isolated from shared crates.

## Implementation sequence

1. Keep the CPU renderer as the deterministic reference.
2. Implement one native backend in a platform-specific crate without changing
   the shared runtime clock contract.
3. Add command parity tests against the CPU reference.
4. Add surface lifecycle, backpressure, and resource-lifetime tests on the
   platform's CI runner and, where required, a real device.
5. Consider a shared asynchronous submission abstraction only after at least
   one native backend demonstrates the concrete requirements. Do not add a
   speculative GPU abstraction to the shared API in advance.

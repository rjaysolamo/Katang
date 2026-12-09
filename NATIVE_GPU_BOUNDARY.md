# Native GPU backend comparison

This document records the concrete Android GLES and iOS Metal behavior
reviewed for M12. It is an implementation audit, not a new rendering API.
The shared `katang-render` CPU renderer remains the deterministic reference.

## Implementations reviewed

- Android lifecycle: `platform/android/src/renderer_lifecycle.rs`.
- Android renderer: `platform/android/src/gles_renderer.rs` and
  `platform/android/src/egl_context.rs`.
- iOS surface and context: `platform/ios/src/metal_surface.rs` and
  `platform/ios/src/metal_context.rs`.
- iOS submission: `platform/ios/src/metal_submission.rs`.
- Existing shared boundary: `NATIVE_RENDER.md`.

## Behavior comparison

| Concern | Android GLES | iOS Metal |
| --- | --- | --- |
| Host surface | Host supplies an acquired `ANativeWindow`; EGL creates and owns the window surface. | Host supplies a retained `CAMetalLayer`; the backend binds it to its Metal device. |
| Device/context | EGL display, GLES context, and EGL window surface are backend-owned. | Retained `MTLDevice` and `MTLCommandQueue` are backend-owned. |
| Target size | Queried from the native window in physical pixels; resize refreshes the viewport. | Host updates `CAMetalLayer.drawableSize` in physical pixels. |
| Target acquisition | The EGL window surface is already bound; presentation uses `eglSwapBuffers`. | `nextDrawable` is acquired per frame and may return `None`; timeout is enabled. |
| Command input | The renderer accepts shared render commands and issues GLES calls. | Prepared commands are encoded into Metal render/blit operations. |
| Submission | GLES commands execute against the current context; `present` calls `eglSwapBuffers`. | A command buffer is encoded, paired with a drawable, then `commit` is called. |
| Completion | The current API has no explicit GPU completion callback. A successful buffer swap is not a portable GPU-idle signal. | The current submit helper does not wait for completion or install a completion handler. GPU completion is asynchronous. |
| Backpressure | Android has a host-testable one-slot lifecycle state machine, but the current GLES present path is synchronous. | Drawable unavailability is represented by `None`; the documented policy is one frame in flight, but a completion-controlled shared slot is not implemented yet. |
| Resize / teardown | Lifecycle transitions reject surface mutation while its logical submission slot is occupied; window replacement creates the new EGL surface before releasing the old one. | Host owns layer size and lifecycle; drawable and encoded resources must remain alive through GPU completion. |
| Errors | Typed EGL, GLES, geometry, shader, and lifecycle errors. | Typed device, queue, pipeline, encoder, and resource errors; drawable absence is a recoverable `Option`. |

## What is genuinely common

Both backends currently consume the same ordered, backend-neutral
`RenderFrame` command model and use physical-pixel target dimensions. Both
keep native surface/device objects in their platform adapter, preserve host
animation timestamps, and need bounded resource lifetime and explicit
failure handling.

These are useful design rules, but they are not yet evidence for a shared
submission interface. The actual submission and completion models differ:
Android currently presents through synchronous EGL buffer swapping, while
Metal commits command buffers whose GPU completion is asynchronous and is
not yet observed by the current submission helper.

## M12 decision

Do **not** add a shared GPU submission trait, shared GPU crate, or shared
resource-handle type in this slice. Such an API would either hide Metal's
asynchronous completion or falsely imply that EGL buffer swap and GPU
completion have identical semantics. It would also force the Android and iOS
adapters to implement hypothetical lifecycle operations that are not
currently symmetric.

Keep the stable shared surface limited to:

- `RenderFrame` and its ordered renderer-independent commands.
- `RenderSize` in physical pixels.
- `CpuRenderer` as the deterministic reference implementation.

Keep device/context creation, surface binding, drawable acquisition,
command encoding, submission, and platform synchronization in their native
adapters. Keep frame timestamps and animation scheduling in the host runtime.

## Evidence required before introducing a shared contract

Revisit a shared submission contract only after both backends expose and test
a comparable completion boundary. In particular:

1. Android must distinguish command submission from GPU completion rather
   than treating `eglSwapBuffers` as completion.
2. Metal must report command-buffer completion and retain every referenced
   resource until that completion is observed.
3. Both adapters must enforce the same documented in-flight limit and define
   what happens when no submission slot or drawable is available.
4. Resize, detach, and device/surface loss must have testable behavior while
   work is outstanding.
5. The CPU reference parity suite must remain independent of native handles.

Until those behaviors exist in both implementations, the smallest stable
boundary is the existing render-command data plus platform-specific
submission code. This keeps M12 evidence-driven and avoids a speculative
abstraction.

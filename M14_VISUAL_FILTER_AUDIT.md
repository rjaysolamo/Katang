# M14 visual filter capability audit

This document records the current filter-related capabilities before introducing
any public filter description API. It is an implementation audit, not a promise
that a backend can execute a filter.

## Existing shared visual values

`katang-visual` currently exposes:

- `Blur`, with a non-negative radius.
- `Shadow`, with offset, blur radius, spread, and color.
- `Glow`, with radius, intensity, and color.
- Normalized `Color` and `Opacity` values.
- `LinearGradient` with validated, ordered stops.

These are parameter values only. They do not describe an image-processing
operation, a render pass, an input/output image, or a composable filter chain.
Their constructors normalize or clamp some invalid numeric values rather than
reporting configuration errors. A new filter API must not silently inherit that
policy where invalid filter parameters should be rejected.

## Current renderer capabilities

| Backend | Current rendering operations | Filter execution evidence |
| --- | --- | --- |
| `CpuRenderer` | Clear, filled rectangles, clipping, straight-alpha RGBA compositing. | No image input, offscreen pass, blur convolution, color-matrix pass, or filter-chain executor. |
| Android GLES | Clear, filled rectangles, viewport clipping, blending, and surface presentation. | Current renderer uses a rectangle shader and has no sampled source texture or filter pass pipeline. |
| iOS Metal | Native Metal command submission for the existing shared draw-command model. | Current submission helper commits encoded work; no shared filter command, image-processing pass, or documented filter capability negotiation exists. |

The shared `RenderFrame` currently contains only ordered clear and rectangle
commands. It has no image/resource input from which a filter could consume
pixels. The native adapters also have different resource and submission
lifecycles, as recorded in `NATIVE_GPU_BOUNDARY.md`.

## M14 decision

Do not add blur or color-adjustment filter descriptors as executable-looking
public features in this audit slice. No current backend demonstrates a complete
filter execution path, and the shared renderer contract has no image-processing
input/output model. Adding descriptors now would create parameters with no
verified consumer and risk implying support that does not exist.

Keep the existing `Blur`, `Shadow`, and `Glow` values as visual parameters.
They must not be described as proof that the renderer executes those effects.

## Contract required before a filter API

Before adding filter descriptors, establish these semantics explicitly:

1. **Input and output:** define whether a filter consumes a complete image,
   a bounded region, or a render target, and how dimensions and pixel formats
   are carried.
2. **Ordering:** a filter chain executes in insertion order. Each stage consumes
   the previous stage's output; no backend may reorder stages unless equivalence
   is proven.
3. **Color space:** distinguish encoded sRGB values from linear-light values.
   Blur and color arithmetic must specify which space they use.
4. **Alpha:** specify straight or premultiplied alpha at each stage. Blur must
   avoid color fringes around transparent pixels; color adjustment must define
   whether alpha is preserved.
5. **Units and bounds:** use explicit pixel-space radii and finite, validated
   ranges. Bound intermediate dimensions and allocation/work requirements.
6. **Capability behavior:** backends report supported filter kinds and limits.
   Unsupported filters return a typed unsupported-feature error by default;
   there is no silent approximation.
7. **CPU fallback:** a CPU implementation is a fallback only after its output
   semantics and resource bounds are defined and tested. The current CPU
   rectangle renderer is not a filter fallback.
8. **Parity:** compare CPU and native output using deterministic fixtures before
   claiming parity. Do not infer GPU support from host-side compilation.

## Smallest justified next implementation

The next implementation slice should begin only after a concrete backend can
consume an image-processing operation. At that point, introduce the smallest
typed descriptor for that operation, validate its parameters, define the
capability/error behavior, and add a CPU reference fixture if its semantics
can be implemented exactly. Keep execution in the backend and keep platform
graphics APIs out of `katang-visual`.

Until that evidence exists, the stable contract remains the existing visual
parameter values and ordered draw-command model.

# M29 Layer Compositing and Blend-Mode Audit

Issue: [#102 — Add explicit layer compositing and blend-mode contracts](https://github.com/rjaysolamo/Katang/issues/102)

## Scope and decision

This audit records the current shared renderer and native backend behavior before introducing any layer or blend-mode API.

**Do not add a generic layer stack or additional blend modes in this slice.** The shared renderer currently has one ordered command stream and one defined compositing operation: straight-alpha source-over for filled rectangles. A new layer abstraction would duplicate that ordering without an existing layer consumer, while additional blend modes would promise behavior that is not represented consistently by all backends.

Preserve the current CPU reference output. Any later API should be additive and justified by a concrete use case, with exact equations and backend support stated explicitly.

## Current shared contract

In `crates/katang-render/src/lib.rs`:

- `RenderFrame` stores a `Vec<DrawCommand>`; `push` appends and `commands` exposes submission order.
- `DrawCommand` currently contains only `Clear(Color)` and `FillRect { rect, color }`.
- `Clear` replaces every target pixel. `FillRect` composites its source color over the existing target pixel.
- `Rect` uses pixel coordinates. The CPU renderer clips rectangles to the render-target bounds and uses half-open pixel-center coverage.
- There is no layer identity, layer opacity, layer-local clip, clip stack, blend-mode selector, offscreen group, or intermediate-layer allocation contract.
- `Color` channels are normalized straight-alpha RGBA values. Conversion to the CPU reference's 8-bit pixels rounds each channel to the nearest integer.

Command order is therefore the only existing ordering contract: commands execute sequentially against the same target. It must not be changed by a future layer API.

## CPU reference compositing

The CPU renderer's `composite` function implements integer straight-alpha source-over:

- (A_o = A_s + round(A_d(255-A_s)/255))
- For each color channel, compute source and destination premultiplied contributions, add them, then divide by the output alpha with integer round-to-nearest.
- If output alpha is zero, return a fully zeroed pixel.

The implementation uses integer arithmetic and explicit rounding, so its exact byte output is deterministic. Existing tests cover an opaque destination with a translucent source, target clipping, pixel-center coverage, invalid geometry, and rejection of a frame before partially mutating the output.

This CPU implementation remains the reference oracle. Do not replace it with floating-point approximations or alter its rounding as part of a layer API.

## Native backend behavior

### Android GLES

`platform/android/src/gles_renderer.rs`:

- Draws filled rectangles using an embedded GLES 3 shader and a straight-alpha `Color`.
- Uses viewport clipping and top-left-origin physical-pixel coordinates.
- Configures separate fixed-function blend factors: RGB uses source-alpha / one-minus-source-alpha; alpha uses one / one-minus-source-alpha.
- Exposes clear, rectangle fill, and presentation operations; it does not expose layers, clip stacks, opacity groups, or selectable blend modes.

The fixed-function path is not evidence that every possible translucent intermediate-target case matches the CPU's straight-alpha byte arithmetic. Keep backend parity claims tied to the existing fixtures and measured results.

### iOS Metal

`platform/ios/src/metal_pipeline.rs`:

- Provides an ordinary rectangle pipeline and a separate exact-compositing pipeline.
- The exact-compositing fragment shader reads the previous RGBA8 target and applies the CPU reference's integer source-over arithmetic.
- Both pipelines disable fixed-function blending; the exact path explicitly samples the prior target.
- The backend does not expose public layer objects or a selectable blend-mode contract.

The explicit Metal compositor is backend implementation detail, not a reason to add Metal concepts to shared crates.

## Current behavior matrix

| Behavior | Shared / CPU | Android GLES | iOS Metal |
| --- | --- | --- | --- |
| Ordered draw commands | Yes | Sequential calls | Sequential command encoding |
| Clear replaces target | Yes | Yes | Yes |
| Filled rectangle | Yes | Yes | Yes |
| Target-bound clipping | Yes | Viewport | Render target / scissor path |
| Source-over alpha | Exact integer CPU reference | Fixed-function separate blend factors | Exact integer compositor |
| Layer opacity / grouping | No | No public contract | No public contract |
| Additional named blend modes | No | No public contract | No public contract |

## Recommendations for the next implementation slice

1. Keep the existing command order and CPU pixel output unchanged.
2. Do not add a public `Layer`, `BlendMode`, or offscreen-group type until a concrete caller needs grouping or a second blend equation.
3. If a real use case appears, first define the color space, straight/premultiplied representation at each boundary, alpha equation, rounding/tolerance, clipping interaction, and coordinate convention.
4. Make unsupported backend behavior explicit. Do not silently approximate an effect or claim parity from compile-only checks.
5. Bound any future intermediate target by dimensions and allocation size before allocating it. Resource ownership must remain with the renderer/backend that creates it.
6. Add CPU reference fixtures first, then backend-specific tests against those fixtures. Include transparent, translucent, and opaque destination cases, not only opaque backgrounds.

## Verification status

This is a source audit and documentation-only contribution. No Rust source, public API, dependency, shader, or runtime behavior is changed. Required code checks have not been run for this documentation-only slice; CI remains the authoritative validation.

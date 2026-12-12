# M30 material and shader contract audit

This audit records the current Rust rendering behavior before introducing a
shared material API. It is scoped to the existing Android GLES 3 and iOS Metal
implementations and the platform-independent rendering crates.

## Existing shared model

- `katang_render::DrawCommand` currently exposes `Clear(Color)` and
  `FillRect { rect, color }`. The color is a renderer-independent
  `katang_visual::Color`; there is no material identifier, shader parameter
  block, texture binding, or pipeline selection in the shared command model.
- `katang_render::AssetDescriptor` carries a host-assigned non-zero ID and a
  declared payload byte count. It deliberately does not load, decode, allocate,
  or own a GPU resource.
- `katang_render::AssetCache<T>` retains host-provided `Arc<T>` values under
  entry-count and declared-payload-byte limits. Those limits do not account for
  decoded, staging, or GPU allocations.

These existing asset types are not GPU resource handles and should not be
reinterpreted as such.

## Backend evidence

### Android GLES 3

`platform/android/src/gles_renderer.rs` embeds one vertex shader and one
fragment shader. The vertex shader maps a rectangle from top-left-origin
physical-pixel coordinates into clip space. The fragment shader outputs the
uniform `u_color`. The renderer configures straight-alpha source-over blending
and draws the shared filled-rectangle command.

The current renderer creates and links this program during renderer
initialization. It does not expose custom shader source, material parameters,
texture resources, sampler state, or a selectable pipeline API.

### iOS Metal

`platform/ios/src/metal_pipeline.rs` embeds one Metal shader library and
creates render pipeline states for the existing rectangle path. The vertex
function consumes packed position/color data; the fragment paths return the
interpolated color or perform the existing exact straight-alpha compositing
operation against the previous target.

The pipeline is configured for the current BGRA8 render-target format. The
backend owns the compiled pipeline states and keeps shader compilation and
pipeline creation inside the iOS adapter. It does not expose caller-authored
shader source, public material parameters, texture/sampler bindings, or
runtime pipeline selection.

## Common capability that exists today

Both native backends can draw the existing solid-color rectangle command.
They implement that behavior with platform-specific shader code and blending
or compositing operations. This is evidence for the existing
`DrawCommand::FillRect` contract, not yet evidence for a separate public
material descriptor.

The backends do not currently demonstrate a common texture, sampler,
multi-parameter material, custom shader, or pipeline-variant use case. Their
native pipeline objects and resource lifetimes also remain platform-specific.

## Recommendation for the M30 implementation sequence

1. Keep the existing solid-color rectangle as the minimal built-in material
   behavior. Do not wrap `Color` in a second public type that adds no
   validation, capability, or ownership semantics.
2. Do not expose custom shader source or a universal shader language.
3. Before adding a public material descriptor, identify the first concrete
   backend consumer that needs more than the existing color command. A
   texture-backed image or a typed multi-parameter effect would be a candidate
   only when an implementation actually consumes it.
4. When that consumer exists, define only the parameters it uses, validate
   them before backend work begins, and make unsupported capabilities explicit.
5. Keep pipeline compilation, native handles, allocation, and GPU resource
   ownership inside the platform backend. Shared descriptors must not pretend
   to own or size backend allocations.
6. Add host-testable descriptor validation and backend-specific contract tests
   alongside the first real consumer. Preserve the CPU renderer as the
   deterministic reference for commands it supports.

## Scope decision

This audit intentionally adds no Rust API and no dependency. The current
implementations provide one common solid-color primitive, already represented
by `DrawCommand::FillRect`; adding a general material system now would be
speculative and would duplicate existing data. M30 remains open for a focused
implementation when a concrete second material capability is introduced.

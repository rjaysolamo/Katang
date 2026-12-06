# iOS Metal alpha-compositing contract

This document records the correctness contract required before the iOS Metal
backend enables translucent `FillRect` commands. The CPU renderer remains the
source of truth.

## Pixel representation

Katang's CPU renderer stores **straight-alpha RGBA8** pixels. RGB channels are
not premultiplied by alpha. The iOS drawable currently uses
`MTLPixelFormatBGRA8Unorm`; channel ordering at the texture boundary does not
change the logical straight-alpha contract.

Prepared vertex colors are quantized to 8-bit channels by
`Pixel::from_color`, then normalized for the vertex payload. Metal output
must reproduce the CPU renderer's 8-bit result, not merely look similar over
an opaque background.

## CPU source-over reference

For source pixel `S` and destination pixel `D`, the CPU implementation in
`katang-render::composite` uses integer arithmetic:

```text
As = S.alpha
Ad = D.alpha
inverse = 255 - As
Aout = As + floor((Ad * inverse + 127) / 255)

if Aout == 0:
    output = (0, 0, 0, 0)

for each RGB channel:
    source_premultiplied = S.channel * As
    destination_premultiplied =
        floor((D.channel * Ad * inverse + 127) / 255)
    output_premultiplied =
        source_premultiplied + destination_premultiplied
    output.channel =
        min(255, floor((output_premultiplied + floor(Aout / 2)) / Aout))

output.alpha = min(255, Aout)
```

The exact integer rounding above is part of the rendering contract. Replacing
it with an approximate floating-point blend is not CPU/GPU parity.

## Why fixed-function blending is not enough

Ordinary fixed-function source-over blending combines RGB into a premultiplied
accumulation. Katang's CPU renderer stores straight-alpha RGB, which requires
dividing the accumulated premultiplied channel by the resulting alpha. The
fixed-function blend unit does not perform that per-pixel division.

Consequently, setting the usual source-alpha / one-minus-source-alpha blend
factors is not a correct implementation of this contract. It can appear
correct over opaque destinations while producing different RGB values when
the destination is translucent or transparent.

Do not enable fixed-function blending and describe it as CPU parity.

## Required GPU architecture

The exact implementation needs to read the previous command result while
writing a different render target:

1. Maintain two bounded, size-matched offscreen textures (ping-pong targets).
2. Initialize the current target from the frame's clear value. A `Clear`
   command replaces all four channels and must not be source-over composited.
3. For each `FillRect`, sample the previous target and composite the prepared
   source color using the integer reference algorithm above.
4. Write the result to the other target, then swap the read/write roles.
5. Copy or render the final result into the drawable for presentation.
6. Never sample a texture while it is simultaneously bound as the render
   attachment. Retain textures and command resources until GPU completion.

The resource design must remain bounded (initially one in-flight frame), handle
drawable resize without releasing in-flight resources, and preserve command
submission order.

## Required parity fixtures

Compare GPU readback byte-for-byte with `CpuRenderer` for at least:

- transparent source over transparent destination;
- translucent source over transparent destination;
- translucent source over translucent destination;
- opaque source over translucent destination;
- repeated overlapping translucent fills;
- clear between two fills, proving clear replacement semantics;
- zero-alpha output, proving RGB is reset to zero;
- channel values around integer rounding boundaries.

A host-side test of the reference arithmetic is useful, but it does not prove
Metal shader output. Apple-target compilation is also not physical-device
parity. Record device, OS, build, and per-fixture byte differences for hardware
validation.

## Current status

The Metal pipeline keeps fixed-function blending disabled and provides
a separate fragment pipeline for the CPU reference's integer straight-alpha
operation. `MetalCompositingTargets` allocates two private BGRA8 textures,
and `encode_composited_frame` records ordered commands through those
ping-pong targets before blitting the final source texture to the drawable.
The encoder avoids sampling from the texture currently bound as the render
target.

This is an implementation milestone, not a parity claim. The iOS-only
`metal_readback::readback_bgra8` helper now copies a private BGRA8 texture to a
shared staging texture, waits for the copy command buffer, and converts the
readback bytes into logical RGBA `Pixel` values. The host-testable
`compare_pixels` helper reports every differing pixel with its row-major
index and (x, y) coordinate, and rejects mismatched buffer lengths.

For a device validation run, call
`metal_readback::validate_frame` once per fixture. It prepares the input,
encodes the compositor, renders the same frame through `CpuRenderer`, appends
a staging blit, commits and waits for the command buffer, then returns every
byte-level mismatch with its pixel coordinates. The command buffer must still
be uncommitted when passed in, and the target pair must remain alive until the
helper returns.

The new helper is infrastructure only: no Metal shader fixture has been run
on Apple hardware yet. BGRA channel interpretation, shader arithmetic on
device, pixel-center coverage at fractional edges, drawable format/size
compatibility, and physical-device parity still require a real device run.
Keep Issue #69 open until byte-for-byte readback comparisons pass.


## Reusable device fixture runner

The iOS crate exposes `metal_fixture_runner::run_compositing_fixtures` for
repeatable hardware validation. The caller creates the existing
`MetalContext`, `MetalPipeline`, and host-owned `MetalSurface`, configures
the layer's drawable size to the requested physical-pixel `RenderSize`, and
passes those values to the runner.

The runner executes eight named cases: transparent over transparent,
translucent over transparent, translucent over translucent, opaque over
translucent, repeated translucent fills, clear between fills, zero-alpha
output, and a low-alpha rounding boundary. It uses the same ordered
`RenderFrame` commands for `validate_frame` and `CpuRenderer`. Each case
gets its own drawable, ping-pong target pair, and command buffer. The
validation path commits and waits synchronously before moving to the next
case, so this remains a diagnostic tool rather than a production frame loop.

A successful call returns one `MetalFixtureResult` per fixture. Inspect
`result.passed()` and `result.mismatches`; a non-empty mismatch list is a
completed parity failure, while `MetalFixtureRunnerError` means the fixture
could not be executed. Record the device model, OS version, build revision,
fixture name, and mismatch coordinates when reporting hardware results.

The runner does not create or configure the host view/layer, and it does not
claim parity until all eight cases pass on a physical Apple device. The host
must serialize access to the context and surface and must not invoke this
synchronous validation path from its production frame loop.

Implementation tracking: [#69](https://github.com/rjaysolamo/Katang/issues/69).


Before encoding a composited frame, the iOS encoder also checks that the
drawable texture dimensions exactly match the offscreen target pair and that
the drawable pixel format is `BGRA8Unorm`. This prevents an incompatible
drawable from reaching the final texture blit. The check is compile-tested;
device-specific drawable behavior still requires a physical-device run.

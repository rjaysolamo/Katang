# katang-wasm

A minimal browser-host frame, canvas command, and surface lifecycle boundary for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

The browser owns `requestAnimationFrame` and the canvas context. Browser glue passes the supplied `DOMHighResTimeStamp` to `BrowserRuntime::on_animation_frame`, then applies translated `Canvas2DFrame` commands to its own `CanvasRenderingContext2D`. The crate does not access the DOM, create a browser clock, or schedule callbacks.

## Responsibilities

- Convert browser animation-frame timestamps from milliseconds to checked nanoseconds.
- Forward timestamps to the existing platform-neutral `NativeRuntime`.
- Expose start, suspend, resume, request-frame, and stop lifecycle operations.
- Reject invalid and backwards timestamps without delivering a frame.
- Translate existing clear and filled-rectangle draw commands into validated Canvas 2D operations.
- Validate non-zero physical canvas dimensions and finite, non-negative rectangle geometry.
- Preserve draw-command order and reject invalid frames before returning a translated command buffer.
- Track browser canvas attachment, visibility suspension, physical resize, and zero-sized backing stores without owning DOM resources.

## Applying translated commands

`Canvas2DFrame::translate` is a host-independent translation layer, not a DOM renderer. The browser host applies each operation to its own context:

- `Clear`: clear the complete physical canvas, set the fill color, and paint the complete canvas. Clearing first preserves replacement semantics rather than source-over compositing.
- `FillRect`: set the fill color and call `fillRect` with the supplied physical-pixel rectangle.

Canvas 2D's default source-over compositing matches the current filled-rectangle command contract. The host is responsible for setting the canvas backing-store dimensions in physical pixels before translating/rendering a frame.

## Browser surface lifecycle

`BrowserCanvasSurface` tracks host-observed state independently from `BrowserRuntime`:

- Call `attach(size)` after the host acquires and configures its canvas/context.
- Call `resize(size)` after the backing-store dimensions change. Pass physical pixels, not CSS logical dimensions.
- A zero width or height is accepted as a non-renderable surface; no frame should be submitted until a later non-zero resize.
- Call `suspend()` when the host hides or temporarily disables the surface, and `resume()` when it becomes active again.
- Call `detach()` after the host releases its context/resources. Detaching clears the recorded size and permits a later attach.

The surface state machine does not register visibility or resize observers and does not mutate the canvas. The host must update both the surface state and `BrowserRuntime` consistently. In particular, document visibility suspension should suspend both; a zero-sized surface should suppress rendering without inventing animation time.

## Scope boundary

This is a host-independent Rust lifecycle and command adapter, not a complete browser integration. DOM event registration, `requestAnimationFrame` registration/cancellation, canvas context acquisition, resize observation, and device/context-loss handling remain browser-host work. No WebGPU availability is assumed.

## Build

```bash
cargo test -p katang-wasm
cargo build -p katang-wasm --target wasm32-unknown-unknown --release
```

## License

MIT OR Apache-2.0.

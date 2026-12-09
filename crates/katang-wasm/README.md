# katang-wasm

A minimal browser-host frame and Canvas 2D command boundary for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

The browser owns `requestAnimationFrame` and the canvas context. Browser glue passes the supplied `DOMHighResTimeStamp` to `BrowserRuntime::on_animation_frame`, then applies translated `Canvas2DFrame` commands to its own `CanvasRenderingContext2D`. The crate does not access the DOM, create a browser clock, or schedule callbacks.

## Responsibilities

- Convert browser animation-frame timestamps from milliseconds to checked nanoseconds.
- Forward timestamps to the existing platform-neutral `NativeRuntime`.
- Expose start, suspend, resume, request-frame, and stop lifecycle operations.
- Reject invalid and backwards timestamps without delivering a frame.
- Translate existing clear and filled-rectangle draw commands into validated Canvas 2D operations.
- Validate non-zero physical canvas dimensions and finite, non-negative rectangle geometry.
- Preserve draw-command order and reject invalid frames before returning a translated command buffer.

## Applying translated commands

`Canvas2DFrame::translate` is a host-independent translation layer, not a DOM renderer. The browser host applies each operation to its own context:

- `Clear`: clear the complete physical canvas, set the fill color, and paint the complete canvas. Clearing first preserves replacement semantics rather than source-over compositing.
- `FillRect`: set the fill color and call `fillRect` with the supplied physical-pixel rectangle.

Canvas 2D's default source-over compositing matches the current filled-rectangle command contract. The host is responsible for setting the canvas backing-store dimensions in physical pixels before translating/rendering a frame.

The host should suspend the runtime when the document is hidden and resume it when visible. A resumed runtime starts with a zero delta so background time is excluded.

## Scope boundary

This is a host-independent Rust command adapter, not a complete browser integration. DOM event registration, `requestAnimationFrame` registration/cancellation, canvas context acquisition, resize observation, and device-loss handling remain browser-host work. No WebGPU availability is assumed.

## Build

```bash
cargo test -p katang-wasm
cargo build -p katang-wasm --target wasm32-unknown-unknown --release
```

## License

MIT OR Apache-2.0.

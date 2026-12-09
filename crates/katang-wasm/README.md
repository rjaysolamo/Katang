# katang-wasm

A minimal Rust browser-host frame, Canvas 2D execution, command translation, and surface lifecycle adapter for the [Katang](https://github.com/rjaysolamo/Katang) animation engine.

## Responsibilities

- Convert browser animation-frame timestamps from milliseconds to checked nanoseconds.
- Forward timestamps to the existing platform-neutral `NativeRuntime`.
- Translate clear and filled-rectangle draw commands into validated Canvas 2D operations.
- Acquire a browser-owned `HtmlCanvasElement` and its `CanvasRenderingContext2D` through Rust WebAssembly bindings.
- Execute translated clear and filled-rectangle commands in submission order.
- Track attachment, visibility suspension, physical resize, and zero-sized backing stores.
- Leave DOM insertion/removal, resize observation, visibility events, and `requestAnimationFrame` scheduling to the browser host.

## Browser Canvas 2D host

On `wasm32`, `BrowserCanvasHost::new(canvas)` acquires the canvas's 2D context. The host can then call:

- `resize(width, height)` with physical backing-store pixels after observing a layout change.
- `suspend()` / `resume()` when the host observes document or component visibility changes.
- `render(&frame)` to execute a `Canvas2DFrame` whose size matches the current backing store.
- `detach()` after the host removes the canvas from its own UI tree.

A `Clear` command clears the backing store before painting the replacement color. `FillRect` uses Canvas 2D source-over compositing. Frames are rejected when the surface is detached, suspended, zero-sized, or dimensionally mismatched.

The browser host owns scheduling. It should pass the exact `DOMHighResTimeStamp` supplied by `requestAnimationFrame` to `BrowserRuntime::on_animation_frame`; this crate does not register callbacks or create a clock.

## Platform boundary

Browser bindings are target-specific dependencies and are compiled only for `wasm32`. The shared runtime, render model, command translation, and surface state machine remain independent of DOM and browser APIs. No hand-written JavaScript or WebGPU dependency is introduced. Standard wasm-bindgen-generated JavaScript glue is part of the WebAssembly build output.

## Build

```bash
cargo test -p katang-wasm
rustup target add wasm32-unknown-unknown
cargo build -p katang-wasm --target wasm32-unknown-unknown --release
```

## License

MIT OR Apache-2.0.

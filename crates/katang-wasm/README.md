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

A `Clear` command clears the backing store before painting the replacement color. `FillRect` uses Canvas 2D source-over compositing. Frames are rejected when the surface is detached, suspended, zero-sized, or dimensionally mismatched. A resize attempted after detachment is rejected before the canvas backing store is mutated.

## Coordinated browser host

On `wasm32`, `BrowserHost<C>` combines `BrowserRuntime<C>` and `BrowserCanvasHost` so the browser application can forward lifecycle events through one Rust API:

- `start()` rejects detached or zero-sized surfaces.
- `frame_requested()` tells the browser host whether it should schedule the next callback. It returns false while the surface is detached, suspended, or zero-sized, even if the runtime still has pending frame demand.
- `on_animation_frame(timestamp_ms)` rejects frames while the surface is not renderable and forwards the browser-provided timestamp to the shared runtime.
- `render(&frame)` requires a running runtime and a frame matching the physical canvas dimensions.
- `resize(width, height)` updates the backing store and tracked surface size. A zero-sized resize suppresses frame demand; a later non-zero resize allows pending runtime demand to be scheduled again.
- `suspend()` / `resume()` update both runtime and canvas lifecycle state.
- `detach()` stops the runtime and marks the canvas surface detached.

The browser application still registers DOM listeners and schedules the next animation frame based on `frame_requested()` and the boolean returned by `on_animation_frame`. The coordinator does not create a clock or install event handlers.

## Browser integration test

The WebAssembly integration test runs in headless Chrome. It creates and attaches a real DOM canvas, forwards a browser frame timestamp through `BrowserHost`, executes translated Canvas 2D commands, and reads a pixel back from the browser context. It also checks zero-size restoration and detachment behavior.

Run it locally with Chrome and ChromeDriver installed:

```bash
cargo install wasm-pack --locked
wasm-pack test --headless --chrome crates/katang-wasm
```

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

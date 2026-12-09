# katang-wasm

A minimal browser-host frame boundary for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate deliberately does not access the DOM, create a browser clock, or schedule callbacks. Browser glue owns `requestAnimationFrame`, passes its supplied `DOMHighResTimeStamp` to `BrowserRuntime::on_animation_frame`, and schedules another callback only when the method returns `true`.

## Responsibilities

- Convert browser animation-frame timestamps from milliseconds to checked nanoseconds.
- Forward timestamps to the existing platform-neutral `NativeRuntime`.
- Expose start, suspend, resume, request-frame, and stop lifecycle operations.
- Reject invalid and backwards timestamps without delivering a frame.

The host should suspend the runtime when the document is hidden and resume it when visible. A resumed runtime starts with a zero delta so background time is excluded.

## Scope boundary

This is the Rust adapter foundation, not a complete browser integration. DOM event registration, `requestAnimationFrame` registration/cancellation, canvas or WebGPU rendering, resize observation, and device-loss handling remain host-adapter work. No WebGPU availability is assumed.

## Build

```bash
cargo test -p katang-wasm
cargo build -p katang-wasm --target wasm32-unknown-unknown --release
```

## License

MIT OR Apache-2.0.

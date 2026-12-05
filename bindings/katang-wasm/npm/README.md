# @katang/wasm

JavaScript and TypeScript bindings for the Katang animation engine. Animation timing, easing, and interpolation remain implemented in Rust; the host supplies monotonic timestamps.

## Requirements

- Rust stable
- The `wasm32-unknown-unknown` target
- `wasm-pack`
- Node.js 20+ and npm

Install the WASM target and wasm-pack:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

## Build

From this directory:

```bash
npm install
npm run build
```

The build generates the wasm-bindgen package under `pkg/` and TypeScript output under `dist/`.

## Example

```ts
import { KatangTween } from "@katang/wasm";

const tween = await KatangTween.create({
  from: 0,
  to: 320,
  durationMs: 600,
  easing: "out-cubic",
});

tween.play(performance.now());

function frame(now: number): void {
  const value = tween.tick(now);

  if (value !== null) {
    element.style.transform = `translateX(${value}px)`;
  }

  if (tween.state === "running" || tween.state === "scheduled") {
    requestAnimationFrame(frame);
  }
}

requestAnimationFrame(frame);
```

## Supported easing names

`linear`, `in-quad`, `out-quad`, `in-out-quad`, `in-cubic`, `out-cubic`, `in-out-cubic`, `in-quart`, `out-quart`, `in-out-quart`, `out-sine`, `in-out-sine`, `in-back`, `out-back`, `in-out-back`, `out-expo`, `out-elastic`, and `out-bounce`.

## Timing contract

Pass timestamps from one monotonic clock consistently. In browsers, use the timestamp supplied to the `requestAnimationFrame` callback. Do not mix timestamps from `Date.now()` and `performance.now()`.

The package does not schedule frames or mutate the DOM. It only returns sampled values; your application owns rendering and frame scheduling.

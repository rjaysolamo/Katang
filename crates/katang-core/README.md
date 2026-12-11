# katang-core

Browser-independent animation lifecycle and deterministic time progression for the [Katang](https://github.com/rjaysolamo/Katang) animation engine.

`katang-core` provides the shared animation configuration, lifecycle state, frame sampling, and host-driven timing primitives used by Katang's higher-level animation crates.

## Features

- Deterministic progression from caller-supplied timestamps
- Explicit animation lifecycle controls
- No browser, windowing, or graphics API dependencies
- Designed for native and web host integrations
- Rust-first API with workspace lint policies

## Installation

```toml
[dependencies]
katang-core = "0.1"
```

Or use Cargo:

```bash
cargo add katang-core
```

## Usage

The core crate exposes the configuration and lifecycle primitives used by the other Katang crates. A typical application creates an animation configuration and advances its animation from the host's monotonic frame callback.

```rust
use katang_core::AnimationConfig;

let config = AnimationConfig::new(800.0);
# let _ = config;
```

Higher-level animation composition is available through crates such as `katang-tween`, `katang-easing`, and `katang-scheduler`.

## Accessibility and reduced motion

The crate exposes host-provided `MotionPreference`, application-selected
`MotionPolicy`, and per-animation `MotionImportance` values. Resolve them
explicitly at the application boundary; the crate does not detect platform
settings or automatically alter animations. See the
[animation primitives guide](../../docs/ANIMATION_PRIMITIVES.md#accessibility-and-reduced-motion)
for policy behavior and an integration example.

## Timing model

The host application owns the event loop and supplies monotonic timestamps. `katang-core` does not create timers, spawn threads, or manage a platform frame clock. Keep timestamps in a consistent unit (milliseconds when using the APIs shown in the workspace examples).

## Documentation

- [API documentation](https://docs.rs/katang-core)
- [Katang repository](https://github.com/rjaysolamo/Katang)
- [Workspace README](https://github.com/rjaysolamo/Katang#readme)

## License

Licensed under either [MIT](https://github.com/rjaysolamo/Katang/blob/main/LICENSE-MIT) or [Apache-2.0](https://github.com/rjaysolamo/Katang/blob/main/LICENSE-APACHE), at your option.

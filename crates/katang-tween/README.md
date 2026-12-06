# katang-tween

Typed, renderer-independent tweens for the [Katang](https://github.com/rjaysolamo/Katang) animation engine.

This crate composes animation configuration, easing, and typed interpolation into reusable tweens. The host application supplies monotonic timestamps and controls when samples are requested.

## Installation

```bash
cargo add katang-tween
```

## Features

- Typed start and end values.
- Configurable easing curves.
- Deterministic sampling from host-supplied timestamps.
- No owned event loop, timer, or rendering backend.

## Usage

See the [API documentation](https://docs.rs/katang-tween) and the workspace examples for complete construction and sampling examples.

## Related crates

- [katang-core](https://docs.rs/katang-core)
- [katang-easing](https://docs.rs/katang-easing)
- [katang-interpolate](https://docs.rs/katang-interpolate)

## License

MIT OR Apache-2.0.

# katang-visual

Renderer-independent visual effect values for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate models visual parameters as typed Rust values that can be interpolated and consumed by rendering backends. It describes visual data without performing drawing or depending on a specific graphics API.

## Installation

```bash
cargo add katang-visual
```

## Features

- Typed color and opacity values.
- Gradient and visual effect primitives.
- Blur, shadow, and glow data.
- Interpolation support for animatable values.

## Usage

See the [API documentation](https://docs.rs/katang-visual) for available types, constructors, and validation rules.

## Related crates

- [katang-interpolate](https://docs.rs/katang-interpolate)
- [katang-render](https://docs.rs/katang-render)

## License

MIT OR Apache-2.0.

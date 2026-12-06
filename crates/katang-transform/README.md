# katang-transform

Renderer-independent 2D and 3D transform primitives for the [Katang](https://github.com/rjaysolamo/Katang) animation engine.

This crate provides typed geometric transform values, including 3D vectors, quaternion rotations, and transform interpolation. It does not depend on a graphics API or perform rendering.

## Installation

```bash
cargo add katang-transform
```

## Features

- Typed 2D and 3D transform data.
- Quaternion rotation values and interpolation.
- Renderer-independent transform composition.

## Usage

See the [API documentation](https://docs.rs/katang-transform) for constructors, validation rules, and interpolation APIs.

## Related crates

- [katang-interpolate](https://docs.rs/katang-interpolate)
- [katang-tween](https://docs.rs/katang-tween)

## License

MIT OR Apache-2.0.

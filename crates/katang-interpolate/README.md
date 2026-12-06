# katang-interpolate

Typed interpolation primitives for the [Katang](https://github.com/rjaysolamo/Katang) animation engine.

This crate defines the interpolation foundation used to blend supported values between endpoints. It keeps value interpolation independent of clocks, rendering backends, and platform APIs.

## Installation

```bash
cargo add katang-interpolate
```

## Usage

Use the crate's interpolation trait and supported value types to sample values between endpoints. Consult the [API documentation](https://docs.rs/katang-interpolate) for supported types and method signatures.

## Design

- Typed interpolation instead of repeated runtime parsing.
- Renderer- and platform-independent.
- Designed for use by tweens, transforms, visual values, and other Katang crates.

## Related crates

- [katang-tween](https://docs.rs/katang-tween)
- [katang-transform](https://docs.rs/katang-transform)
- [katang-visual](https://docs.rs/katang-visual)

## License

MIT OR Apache-2.0.

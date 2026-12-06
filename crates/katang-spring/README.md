# katang-spring

Deterministic analytical spring physics for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate provides spring-based motion using analytical progression rather than frame-rate-dependent numerical stepping. It is intended for smooth, predictable animation sampling across host platforms.

## Installation

```bash
cargo add katang-spring
```

## Features

- Analytical damped spring motion.
- Deterministic sampling from explicit time values.
- Scalar and supported multi-dimensional values.
- No platform clock or rendering dependency.

## Usage

See the [API documentation](https://docs.rs/katang-spring) and workspace examples for spring configuration and sampling.

## Related crates

- [katang-core](https://docs.rs/katang-core)
- [katang-interpolate](https://docs.rs/katang-interpolate)
- [katang-scheduler](https://docs.rs/katang-scheduler)

## License

MIT OR Apache-2.0.

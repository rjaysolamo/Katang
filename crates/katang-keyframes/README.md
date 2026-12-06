# katang-keyframes

Typed keyframe tracks for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate provides multi-segment keyframe animation with per-segment easing and configurable repeat and reverse playback. It uses Katang's shared lifecycle and interpolation primitives.

## Installation

```bash
cargo add katang-keyframes
```

## Features

- Typed keyframe values.
- Per-segment easing.
- Repeat counts and alternating reverse playback.
- Deterministic sampling from host-supplied timestamps.

## Usage

See the [API documentation](https://docs.rs/katang-keyframes) and workspace examples for track construction and playback configuration.

## Related crates

- [katang-core](https://docs.rs/katang-core)
- [katang-easing](https://docs.rs/katang-easing)
- [katang-scheduler](https://docs.rs/katang-scheduler)

## License

MIT OR Apache-2.0.

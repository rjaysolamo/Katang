# katang-timeline

Deterministic timeline primitives for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate provides timeline-oriented scheduling primitives for organizing animation work over a shared time domain. Timing remains deterministic and driven by timestamps supplied by the host.

## Installation

```bash
cargo add katang-timeline
```

## Design

- Timeline operations use explicit time values.
- No platform event loop or wall-clock ownership.
- Integrates with Katang's shared animation lifecycle.

## Usage

See the [API documentation](https://docs.rs/katang-timeline) for the current timeline types and supported operations.

## Related crates

- [katang-core](https://docs.rs/katang-core)
- [katang-scheduler](https://docs.rs/katang-scheduler)

## License

MIT OR Apache-2.0.

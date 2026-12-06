# katang-scheduler

Generic animation scheduling for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate coordinates multiple animation tasks through stable handles and host-driven time progression. It is designed to keep scheduling deterministic without owning a platform clock or event loop.

## Installation

```bash
cargo add katang-scheduler
```

## Features

- Multi-animation scheduling.
- Stable handles for scheduled work.
- Host-supplied timestamps and deterministic progression.
- Integrates with Katang's core lifecycle and tween primitives.

## Usage

See the [API documentation](https://docs.rs/katang-scheduler) and workspace examples for scheduler construction, registration, and ticking.

## Related crates

- [katang-core](https://docs.rs/katang-core)
- [katang-tween](https://docs.rs/katang-tween)

## License

MIT OR Apache-2.0.

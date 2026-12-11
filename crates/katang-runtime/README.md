# katang-runtime

Platform-neutral native runtime lifecycle for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate coordinates host-driven frame callbacks with Katang's animation scheduler and rendering contracts. It validates monotonic timestamps, tracks frame deltas, and coordinates suspend/resume behavior without owning a native event loop.

## Installation

```bash
cargo add katang-runtime
```

## Features

- Host-driven frame lifecycle.
- Monotonic timestamp validation and frame delta calculation.
- Suspend/resume coordination that excludes background time.
- Scheduler integration for active and delayed animations.
- No operating-system or graphics API binding.

## Usage

Run the deterministic host-driven scheduler example from the workspace root:\n\n```bash\ncargo run -p katang-runtime --example host_driven_animation\n```\n\nThe example uses fixed monotonic nanosecond timestamps to demonstrate how a host feeds frames into `NativeRuntime` and how `ScheduledRuntime` samples an animation. A real application must replace the fixed sequence with timestamps from its own monotonic frame clock. See the [runtime lifecycle guide](../../docs/RUNTIME_LIFECYCLE.md) and [API documentation](https://docs.rs/katang-runtime) for lifecycle setup and frame integration.

## Design boundary

The host remains responsible for its event loop, frame callback registration, and timestamp source. This crate does not create threads, timers, windows, or platform resources.

## Related crates

- [katang-core](https://docs.rs/katang-core)
- [katang-scheduler](https://docs.rs/katang-scheduler)
- [katang-render](https://docs.rs/katang-render)

## License

MIT OR Apache-2.0.

# katang-easing

Easing functions for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate provides reusable easing curves for mapping normalized animation progress to motion curves. It includes families such as linear, polynomial, sinusoidal, exponential, back, elastic, and bounce easing.

## Installation

```bash
cargo add katang-easing
```

## Usage

Use an easing curve with Katang's tweening APIs. See the [API documentation](https://docs.rs/katang-easing) for the available curve types and exact signatures.

## Design

- Pure Rust easing calculations.
- No browser, windowing, or graphics API dependency.
- Intended to be shared by native and web host applications.

## Related crates

- [katang-core](https://docs.rs/katang-core)
- [katang-tween](https://docs.rs/katang-tween)

## License

MIT OR Apache-2.0.

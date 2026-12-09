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
- Deterministic, bounded 2D particle simulation with caller-driven time.
- Interpolation support for animatable values.

## Particle simulation

Particle coordinates and velocities use application-defined units. Configure a bounded emitter, provide a deterministic seed, and advance it with elapsed seconds from the host:

```rust
use katang_interpolate::Point2;
use katang_visual::{ParticleEmitterConfig, ParticleSystem};

let config = ParticleEmitterConfig::new(
    256,
    24.0,
    2.0,
    Point2 { x: 0.0, y: 0.0 },
    Point2 { x: -20.0, y: -40.0 },
    Point2 { x: 20.0, y: -10.0 },
    Point2 { x: 0.0, y: 9.8 },
)?;
let mut particles = ParticleSystem::new(config, 1234)?;
particles.update(1.0 / 60.0)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Updates use semi-implicit Euler integration: velocity is advanced by gravity before position. Existing particles advance and expire before new particles are emitted; newly emitted particles start at age zero. When the configured capacity is full, excess scheduled emissions are dropped. No clock, thread, renderer, or global random state is created by this crate.

## Related crates

- [katang-interpolate](https://docs.rs/katang-interpolate)
- [katang-render](https://docs.rs/katang-render)

## License

MIT OR Apache-2.0.

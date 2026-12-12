# M28 Deterministic 2D Physical Simulation Audit

Issue: [#101 — Add deterministic 2D physical motion simulation primitives](https://github.com/rjaysolamo/Katang/issues/101)

## Scope and decision

This audit compares the existing analytical spring and particle implementations with the proposed 2D physical-body simulation.

**Do not add another particle system or a general-purpose physics engine.** KATANG already has two distinct motion models:

- `katang-spring` analytically solves a damped oscillator for scalar values and `Point2`. It is frame-rate independent and models motion toward a target.
- `katang-visual::particle` simulates bounded, short-lived particles with velocity, gravity, lifetime, deterministic seeded emission, and semi-implicit Euler updates.

Neither is a reusable physical-body simulation with mass, accumulated forces, damping, and a fixed-step integration contract. M28 should fill only that gap, without changing either existing API.

## Existing implementation

### Analytical springs

In `crates/katang-spring/src/lib.rs`:

- `SpringValue` supports `f64`, `f32`, and `Point2`.
- `SpringConfig` validates positive finite mass and stiffness and non-negative finite damping.
- The spring solves under-, critically-, and over-damped motion analytically from host-provided monotonic timestamps.
- Position and velocity are sampled without per-frame numerical integration.

This is appropriate for target-seeking animation. It is not a general simulation of bodies acted on by arbitrary forces.

### Particle simulation

In `crates/katang-visual/src/particle.rs`:

- `ParticleEmitterConfig` validates capacity, emission rate, lifetime, origin, velocity bounds, and gravity.
- `ParticleSystem` reserves bounded storage and uses a deterministic seeded generator.
- Existing particles advance with semi-implicit Euler integration using the caller's supplied delta; expired particles are removed before new particles are emitted.
- When capacity is full, newly scheduled particles are dropped.
- Updates validate arithmetic before mutating existing particles.

The particle model intentionally owns emitter concerns: spawning, lifetime, capacity, and overflow. It has no mass, force accumulation, configurable body damping, collision response, or fixed-step accumulator. Its per-call delta semantics should not silently become the M28 body contract.

## Current capability boundary

| Capability | Analytical spring | Particle system | M28 body simulation |
| --- | --- | --- | --- |
| 2D position / velocity | Typed `Point2` value | Yes | Required |
| Mass | Spring coefficient | No | Candidate |
| Arbitrary force accumulation | No | Gravity only | Candidate |
| Damping | Oscillator coefficient | No | Candidate |
| Deterministic seeded spawning | No | Yes | Not required |
| Lifetime / emitter capacity | No | Yes | Not required |
| Fixed-step integration | Not needed for analytic solution | No | Required by issue |
| Collision shapes / response | No | No | Defer until semantics are specified |
| Platform / renderer dependency | No | No | None |

## Recommended implementation boundary

1. Keep the new model separate from `katang-spring` and `katang-visual::particle`. Do not retrofit body semantics into either API.
2. Reuse `katang_interpolate::Point2` for 2D vectors rather than introducing another point type.
3. Define a small body state around position, velocity, and mass. Add force accumulation and damping only with explicit units and validated finite inputs.
4. Use a caller-driven fixed timestep. Define how elapsed time is accumulated, the maximum number of substeps per update, and what happens to excess elapsed time. Never create a clock or background worker.
5. Specify the integration method and update order. Start without collision response; shape/contact semantics can be a later focused slice.
6. Validate the complete next state before committing an update so numerical failure cannot leave only some bodies advanced.
7. Bound body count and per-update work. Avoid a new crate or dependency until a concrete public API and consumer justify one.

## Tests required before expanding the model

- Invalid and non-finite mass, force, damping, timestep, and state are rejected.
- Zero force preserves constant velocity when damping is disabled.
- Constant acceleration follows the documented integration rule.
- Identical initial state and fixed-step sequence produce identical results.
- Excess elapsed time obeys the documented substep cap policy.
- Invalid arithmetic leaves the simulation unchanged.
- Configured body and substep limits are enforced.

## Verification status

This is a source audit and documentation-only contribution. No Rust source, public API, dependency, or runtime behavior is changed. No local Rust checks were run for this documentation-only slice; CI is the validation source.

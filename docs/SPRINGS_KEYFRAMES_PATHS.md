# Springs, Keyframes, and Paths

Katang provides three different ways to describe motion. Choose the primitive
that matches the shape of the movement rather than forcing every animation
into a duration-based tween.

## Choose the motion model

| Primitive | Use it when | What it produces |
| --- | --- | --- |
| `katang-spring` | A value should move toward a target with physical settling | Position and velocity |
| `katang-keyframes` | A value must pass through authored values at known offsets | An interpolated value and playback state |
| `katang-path` | A point must follow authored 2D curve geometry | Positions, tangents, headings, and arc-length estimates |

These crates are renderer-independent. They calculate values; the host decides
which properties to update and when to request another frame.

## Shared clock contract

Pass timestamps from one monotonic clock domain in milliseconds to
`play`, `tick`, and lifecycle methods. Do not mix wall-clock time with frame
timestamps, and do not create a separate clock for each animation. The host
owns the frame loop and samples active animations from that loop.

Invalid input is reported by fallible constructors and sampling methods where
the API returns a `Result`. A tick that cannot produce a valid sample may
return `None`; consult the primitive's method documentation for its exact
behavior.

## Springs: target-driven motion

A spring is appropriate when a target can change while motion is in progress.
It solves damped motion analytically for under-, critical-, and over-damping,
rather than integrating acceleration with frame-sized steps. Its output
contains both the current value and velocity.

`SpringConfig::new(mass, stiffness, damping)` requires finite positive mass
and stiffness and finite non-negative damping. Optional rest thresholds control
when the spring is considered settled. The default thresholds are used unless
overridden.

Retargeting with `set_target` preserves the current position and velocity.
When the spring is running, provide a finite timestamp that is not earlier than
the last accepted sample. This allows a new target to redirect motion without
resetting its momentum.

Run the complete scalar example:

```bash
cargo run -p katang-spring --example basic_spring
```

The example demonstrates configuration validation, sampling, settling, and
velocity-preserving retargeting. `SpringValue` currently has implementations
for `f32`, `f64`, and `Point2`.

## Keyframes: authored timing and values

A `KeyframeTrack<T>` is useful when the path through values is intentional.
Each keyframe has an absolute offset from the beginning of the track, a typed
value, and an easing curve for the segment that starts at that keyframe.

A valid track has at least two keyframes. The first offset must be zero;
subsequent offsets must be finite, non-negative, and strictly increasing.
Values must implement `Interpolate`.

`PlaybackConfig::repeat_count` is the number of additional plays after the
first play. Set `alternate` to reverse the direction on every other iteration.
Playback duration is derived from the final keyframe offset and the number of
iterations.

Run the complete example:

```bash
cargo run -p katang-keyframes --example basic_keyframes
```

Use keyframes for authored sequences. Use a spring when the destination may
change dynamically and velocity continuity matters.

## Paths: geometry independent of playback

`katang-path` models cubic Bezier geometry in logical 2D coordinates. A
`CubicBezier` is defined by a start point, two control points, and an end
point. Its `sample(progress)` parameter is the Bezier parameter, not distance
along the curve; equal progress increments therefore do not promise equal
travel distances.

Use `derivative`, `unit_tangent`, or `heading_radians` when orientation
should follow the curve. A stationary point has no unit tangent or heading, so
these methods can return `None` for that result.

For approximately constant-speed movement, use the arc-length APIs:
`arc_length(tolerance)` returns a conservative lower/upper interval, and
`sample_at_distance` or `sample_at_distance_progress` samples by estimated
distance. Tolerance is an absolute distance in the same logical units as the
control points; it must be finite and greater than zero. If the fixed
subdivision budget cannot meet it, the API returns
`PathError::ToleranceNotMet` rather than silently claiming the requested
accuracy.

A path describes geometry, not a clock or renderer. Pair its sampling with a
host-owned animation or timeline when you need time-based movement.

## Scheduling multiple animations

For multiple animations of one concrete type, `katang-scheduler` can drive
them using one timestamp per host frame. The scheduler does not create a
thread, timer, or frame loop. See the
[animation primitives guide](ANIMATION_PRIMITIVES.md) for the shared
lifecycle, easing, interpolation, tween, and timeline model, and the
[basic scheduler example](../crates/katang-scheduler/examples/basic_scheduler.rs)
for a complete integration.

## Related guides and examples

- [Animation primitives](ANIMATION_PRIMITIVES.md)
- [Audio-reactive inputs](AUDIO_REACTIVE.md)
- `cargo run -p katang-spring --example basic_spring`
- `cargo run -p katang-keyframes --example basic_keyframes`

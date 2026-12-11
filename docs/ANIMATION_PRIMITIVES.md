# Animation Primitives Guide

This guide explains how the foundational animation crates fit together. Each crate has one responsibility, and the host application remains responsible for the frame loop and monotonic clock.

## Data flow

```text
Host frame callback
       |
       | monotonic timestamp (milliseconds)
       v
katang-core: lifecycle and normalized raw progress
       |
       v
katang-easing: raw progress -> eased progress
       |
       v
katang-interpolate: typed value between endpoints
       |
       v
Host renderer / application property
```

`katang-tween` composes the core, easing, and interpolation steps. `katang-timeline` starts multiple core animations at offsets from one supplied start timestamp.

## Responsibilities

| Crate | Responsibility | Important contract |
| --- | --- | --- |
| `katang-core` | One-shot lifecycle, delay, pause/resume, completion | Host supplies monotonic timestamps in milliseconds |
| `katang-easing` | Easing curves | Input is normalized; some curves intentionally overshoot |
| `katang-interpolate` | Typed value interpolation | Implementations define deterministic handling of progress |
| `katang-tween` | Composes timing, easing, and interpolation | Returns raw and eased progress with the typed value |
| `katang-timeline` | Starts multiple core animations at offsets | Does not provide labels, repeats, or conflict resolution |

## A typed tween

Add only the crates used by the application:

```bash
cargo add katang-core katang-easing katang-tween
```

Then create and sample a tween from the host's frame callback:

```rust
use katang_core::AnimationConfig;
use katang_easing::Ease;
use katang_tween::Tween;

let mut tween = Tween::new(0.0_f64, 100.0, AnimationConfig::new(800.0))
    .with_ease(Ease::OutCubic);

tween.play(1_000.0);
let frame = tween.tick(1_400.0).expect("active tween");
assert_eq!(frame.raw_progress, 0.5);
assert_eq!(frame.progress, 0.875);
assert_eq!(frame.value, 87.5);
```

The tween's default easing is linear. `with_ease` selects a different curve. `TweenFrame` exposes `raw_progress` (before easing), `progress` (after easing), `value` (the typed interpolated value), and `completed`.

## Timing and lifecycle rules

- Use one monotonic clock domain and milliseconds consistently for `play`, `pause`, `resume`, and `tick`.
- Do not derive frame time from wall-clock time or create a second animation clock in a renderer.
- `AnimationConfig::new` normalizes negative and non-finite durations to zero. `with_delay` does the same for delay.
- A zero-duration animation completes on its first accepted tick after its delay.
- Paused time is excluded when the animation resumes.
- Non-finite timestamps are ignored. A tick outside the scheduled/running states returns `None`.

## Easing and property bounds

Easing transforms normalized raw progress. Back and elastic curves can overshoot. This is intentional motion behavior, not a lifecycle progress value.

If the destination property has a strict domain, clamp the final property value at the application boundary. For example, opacity should remain within its supported range even when an overshooting easing curve is selected. Do not globally clamp eased progress if the target property is allowed to overshoot.

## Typed interpolation

`Interpolate` lets a tween work with values beyond scalar numbers. The crate currently implements `f32`, `f64`, and `Point2`. Other Katang crates implement it for their own renderer-independent value types.

Implementations should be deterministic and cheap to sample. Keep platform objects, rendering handles, and device resources outside interpolation values.

## Timeline offsets

A timeline applies each entry's offset to the timestamp passed to `play`, then advances its child animations using the timestamp passed to `tick`:

```rust
use katang_core::{Animation, AnimationConfig};
use katang_timeline::Timeline;

let mut timeline = Timeline::new();
timeline.add(0.0, Animation::new(AnimationConfig::new(100.0)));
timeline.add(50.0, Animation::new(AnimationConfig::new(100.0)));
timeline.play(1_000.0);

let frames = timeline.tick(1_050.0);
assert_eq!(frames.len(), 2);
assert_eq!(frames[0].1.progress, 0.5);
assert_eq!(frames[1].1.progress, 0.0);
```

The current API is intentionally small. It does not implement labels, sequential chaining, repeats, or conflict resolution. Do not build an application contract around those capabilities until they are added and documented.

## Accessibility and reduced motion

The `katang-core` motion policy keeps the host preference separate from the
application's decision about how each animation should behave. The host reads
its platform accessibility setting and translates it to
`MotionPreference::Full` or `MotionPreference::Reduced`; KATANG does not
inspect operating-system or browser settings.

Applications choose a policy and classify each animation as
`MotionImportance::Essential` or `MotionImportance::NonEssential`:

- `ReduceAll` reduces both essential and non-essential motion.
- `ReduceNonEssential` preserves essential motion and reduces non-essential motion.
- `DisableNonEssential` reduces essential motion and disables non-essential motion.

Resolve the two inputs at the application boundary:

```rust
use katang_core::{
    AnimationConfig, MotionImportance, MotionPolicy, MotionPreference,
    ReducedMotionBehavior,
};

let policy = MotionPolicy::new(ReducedMotionBehavior::ReduceNonEssential);
let settings = policy.resolve(
    MotionPreference::Reduced, // supplied by the host
    MotionImportance::NonEssential, // chosen by the application
);

if settings.enabled {
    let config = AnimationConfig::new(800.0 * settings.duration_scale);
    // Use config to create the animation. Apply displacement_scale to the
    // animated offset or amplitude at the property boundary.
    let _ = config;
}

// Check allow_repetition before scheduling another cycle.
// Check allow_decorative_effects before adding optional visual effects.
```

`MotionSettings::FULL`, `REDUCED`, and `DISABLED` describe deterministic
adjustments; they do not mutate an existing animation or scheduler. When no
policy is supplied, keep the application's existing animation configuration
unchanged. For disabled motion, applications should present the final state
without starting the animation. Hosts remain responsible for deciding which
animations are essential and for mapping native or web accessibility settings
to the typed preference.

## Host and renderer boundary

Katang does not create a window, timer, thread, browser callback, mobile lifecycle observer, or GPU resource. The host:

1. Owns the platform event loop and requests frames when work is active.
2. Supplies monotonic timestamps in milliseconds.
3. Calls the animation or timeline sampling API.
4. Applies returned values to its own UI or rendering backend.
5. Handles property-specific constraints such as opacity bounds.

For audio-reactive host responsibilities, timestamp freshness, and normalized audio samples, see [Audio-reactive integration](AUDIO_REACTIVE.md).

## Related crate documentation

- [katang-core](../crates/katang-core/README.md)
- [katang-easing](../crates/katang-easing/README.md)
- [katang-interpolate](../crates/katang-interpolate/README.md)
- [katang-tween](../crates/katang-tween/README.md)
- [katang-timeline](../crates/katang-timeline/README.md)

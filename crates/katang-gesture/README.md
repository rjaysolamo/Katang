# katang-gesture

Platform-neutral pointer samples with deterministic drag, swipe, and two-pointer transform tracking.

Hosts translate native pointer/touch events into PointerSample values and
supply monotonic timestamps. Coordinates use one consistent host-defined
logical-pixel space. The crate does not own event listeners, timers, platform
APIs, or animation clocks.

The crate supports drag and swipe recognition plus two-pointer translation,
scale, and rotation tracking. Two-pointer gestures use a fixed pair of distinct
pointer identifiers and a shared monotonic event timeline. The first two
samples establish the baseline; subsequent samples update either tracked
pointer. Releasing either pointer finishes the pair, while cancellation clears
it immediately. A third pointer is outside this primitive's scope.

## Example

```rust
use katang_gesture::{DragGesture, PointerSample};

let mut drag = DragGesture::new();
drag.begin(PointerSample::new(1, 10.0, 20.0, 100.0)?)?;
let movement = drag.update(PointerSample::new(1, 24.0, 28.0, 116.0)?)?;
assert_eq!(movement.total_delta.x(), 14.0);
assert_eq!(movement.total_delta.y(), 8.0);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Swipe recognition

```rust
use katang_gesture::{PointerSample, SwipeConfig, SwipeGesture};

let config = SwipeConfig::new(24.0, 300.0)?;
let mut swipe = SwipeGesture::new(config);
swipe.begin(PointerSample::new(1, 0.0, 0.0, 10.0)?)?;
let recognized = swipe.finish(PointerSample::new(1, 32.0, 4.0, 90.0)?)?;
assert!(recognized.is_some());
# Ok::<(), Box<dyn std::error::Error>>(())
```

A swipe is recognized when Euclidean displacement meets the minimum distance
and elapsed host time is at most the configured maximum. The dominant axis
selects one of the four cardinal directions. A short or slow attempt returns
`Ok(None)` and resets the recognizer; invalid samples return an error without
ending the attempt. Hosts should call `cancel` when native pointer cancellation
or pointer loss occurs.

Run tests with `cargo test -p katang-gesture`.

## Two-pointer transforms

```rust
use katang_gesture::{PointerSample, TwoPointerGesture};

let mut gesture = TwoPointerGesture::new();
gesture.begin(
    PointerSample::new(1, 0.0, 0.0, 10.0)?,
    PointerSample::new(2, 20.0, 0.0, 10.0)?,
)?;
let transform = gesture.update(PointerSample::new(2, 0.0, 40.0, 26.0)?)?;
assert_eq!(transform.scale, 2.0);
assert!(transform.rotation_radians > 1.5);
# Ok::<(), Box<dyn std::error::Error>>(())
```

The output reports centroid translation from the initial midpoint, scale as the
current pointer distance divided by the initial distance, and signed rotation
in radians normalized to [-pi, pi]. The initial pair must have distinct IDs
and nonzero separation. Each accepted update must belong to one of those IDs
and have a timestamp no earlier than the previous accepted event. The host
should call `finish(pointer_id)` when either tracked pointer is released, or
`cancel()` when the platform cancels or loses the gesture.

# katang-gesture

Platform-neutral pointer samples and deterministic single-pointer drag and swipe recognition.

Hosts translate native pointer/touch events into PointerSample values and
supply monotonic timestamps. Coordinates use one consistent host-defined
logical-pixel space. The crate does not own event listeners, timers, platform
APIs, or animation clocks.

The crate supports drag begin, movement, normal finish, and cancellation, plus
single-pointer swipe recognition using explicit distance and duration thresholds.
Multi-pointer gestures, pinch, and rotation remain separate follow-up work.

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

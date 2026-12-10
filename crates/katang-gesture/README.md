# katang-gesture

Platform-neutral pointer samples and deterministic single-pointer drag tracking.

Hosts translate native pointer/touch events into PointerSample values and
supply monotonic timestamps. Coordinates use one consistent host-defined
logical-pixel space. The crate does not own event listeners, timers, platform
APIs, or animation clocks.

The first implementation slice supports drag begin, movement, normal finish,
and cancellation/pointer loss. Multi-pointer gestures, swipe recognition,
pinch, and rotation are intentionally separate follow-up work.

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

Run tests with cargo test -p katang-gesture.

//! Run with: cargo run -p scylla-tween --example basic_tween

use scylla_core::AnimationConfig;
use scylla_easing::Ease;
use scylla_tween::Tween;

fn main() {
    let mut opacity = Tween::new(0.0_f64, 1.0, AnimationConfig::new(600.0))
        .with_ease(Ease::OutCubic);

    // The host supplies monotonic timestamps in milliseconds.
    opacity.play(0.0);

    for timestamp_ms in [0.0, 100.0, 200.0, 300.0, 450.0, 600.0] {
        if let Some(frame) = opacity.tick(timestamp_ms) {
            println!(
                "time={timestamp_ms:>5.0}ms opacity={:.3} progress={:.3} done={}",
                frame.value, frame.progress, frame.completed
            );
        }
    }
}

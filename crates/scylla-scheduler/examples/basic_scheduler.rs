//! Demonstrates scheduling multiple typed tweens with one shared frame clock.

use scylla_core::AnimationConfig;
use scylla_easing::Ease;
use scylla_scheduler::Scheduler;
use scylla_tween::Tween;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut scheduler = Scheduler::new();

    // Register two independent scalar tweens with different durations and easing.
    let horizontal = scheduler.add(
        Tween::new(0.0_f64, 320.0, AnimationConfig::new(500.0))
            .with_ease(Ease::OutCubic),
    )?;
    let opacity = scheduler.add(
        Tween::new(0.0_f64, 1.0, AnimationConfig::new(250.0))
            .with_ease(Ease::OutSine),
    )?;

    // Start both animations using the same monotonic clock.
    scheduler.play(horizontal, 0.0)?;
    scheduler.play(opacity, 0.0)?;

    // A real application calls tick from requestAnimationFrame or its
    // platform-native frame callback, passing that callback's timestamp.
    for timestamp_ms in [16.0, 32.0, 48.0, 64.0, 128.0, 256.0, 512.0] {
        scheduler.tick(timestamp_ms, |handle, frame| {
            if handle == horizontal {
                println!("horizontal position: {:.1}", frame.value);
            } else if handle == opacity {
                println!("opacity: {:.2}", frame.value);
            }
        });
    }

    // Remove completed entries after the host has consumed their final frames.
    scheduler.remove_finished();
    Ok(())
}

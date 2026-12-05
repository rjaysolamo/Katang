//! Demonstrates Katang spring motion and velocity-preserving retargeting.

use katang_spring::{Spring, SpringConfig};

fn main() {
    let config = match SpringConfig::new(1.0, 170.0, 26.0) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("Invalid spring configuration: {error:?}");
            return;
        }
    };
    let mut spring = match Spring::new(0.0_f64, 320.0, config) {
        Ok(spring) => spring,
        Err(error) => {
            eprintln!("Could not create spring: {error:?}");
            return;
        }
    };

    spring.play(0.0);
    for frame_index in 0..=120 {
        let timestamp_ms = f64::from(frame_index) * (1000.0 / 60.0);
        if let Some(frame) = spring.tick(timestamp_ms) {
            println!(
                "time={timestamp_ms:>7.2}ms position={:>8.3} velocity={:>8.3}",
                frame.value, frame.velocity
            );
            if frame.settled {
                break;
            }
        }
    }

    // Retargeting preserves the spring's current position and velocity.
    let now_ms = 2_100.0;
    if let Err(error) = spring.set_target(80.0, now_ms) {
        eprintln!("Could not retarget spring: {error:?}");
        return;
    }
    for frame_index in 1..=120 {
        let timestamp_ms = now_ms + f64::from(frame_index) * (1000.0 / 60.0);
        if let Some(frame) = spring.tick(timestamp_ms) {
            println!(
                "retarget time={timestamp_ms:>7.2}ms position={:>8.3} velocity={:>8.3}",
                frame.value, frame.velocity
            );
            if frame.settled {
                break;
            }
        }
    }
}

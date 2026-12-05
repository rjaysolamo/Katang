//! Demonstrates multi-segment keyframe animation with alternate playback.

use scylla_easing::Ease;
use scylla_keyframes::{Keyframe, KeyframeTrack, PlaybackConfig};

fn main() {
    let keyframes = vec![
        Keyframe::new(0.0, 0.0_f64, Ease::OutCubic),
        Keyframe::new(250.0, 320.0, Ease::InOutSine),
        Keyframe::new(500.0, 120.0, Ease::OutBack),
    ];
    let mut track = match KeyframeTrack::new(keyframes).and_then(|track| {
        track.with_playback(PlaybackConfig {
            repeat_count: 1,
            alternate: true,
        })
    }) {
        Ok(track) => track,
        Err(error) => {
            eprintln!("Invalid keyframe track: {error:?}");
            return;
        }
    };

    track.play(0.0);
    for frame_index in 0..=60 {
        let now_ms = f64::from(frame_index) * (1000.0 / 60.0);
        if let Some(frame) = track.tick(now_ms) {
            println!(
                "time={now_ms:>7.2}ms value={:>8.3} iteration={} reversed={}",
                frame.value, frame.iteration, frame.reversed
            );
            if frame.completed {
                break;
            }
        }
    }
}

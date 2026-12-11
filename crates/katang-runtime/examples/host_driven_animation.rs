//! Demonstrates advancing a scheduled animation with host-provided frame timestamps.
//!
//! Run from the workspace root with:
//!
//! ```bash
//! cargo run -p katang-runtime --example host_driven_animation
//! ```

use std::error::Error;

use katang_core::{Animation, AnimationConfig, AnimationFrame};
use katang_render::FrameTimestamp;
use katang_runtime::{NativeRuntime, ScheduledRuntime};

fn main() -> Result<(), Box<dyn Error>> {
    let mut runtime = NativeRuntime::new(ScheduledRuntime::new(|_, frame: AnimationFrame| {
        println!(
            "animation progress: {:.0}% (completed: {})",
            frame.progress * 100.0,
            frame.completed
        );
    }));

    let handle = runtime
        .callback_mut()
        .scheduler_mut()
        .add(Animation::new(AnimationConfig::new(100.0)))?;
    runtime.callback_mut().scheduler_mut().play(&handle, 0.0)?;

    runtime.start();

    // A real host supplies these values from its monotonic frame clock.
    // The fixed sequence keeps this example deterministic and reproducible.
    for timestamp_nanos in [0, 25_000_000, 50_000_000, 75_000_000, 100_000_000] {
        if !runtime.on_frame(FrameTimestamp::from_nanos(timestamp_nanos))? {
            break;
        }
    }

    Ok(())
}

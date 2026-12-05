//! Dependency-free scheduler tick microbenchmark.
//!
//! Run with:
//! `cargo bench -p katang-scheduler --bench tick`
//!
//! Results are observational baselines, not CI thresholds. Compare runs on the
//! same machine, toolchain, power profile, and build configuration.

use std::hint::black_box;
use std::time::Instant;

use katang_core::AnimationConfig;
use katang_easing::Ease;
use katang_scheduler::Scheduler;
use katang_tween::Tween;

const FRAME_COUNT: u64 = 1_000;
const ANIMATION_COUNTS: [usize; 3] = [100, 1_000, 10_000];

fn benchmark_tick(animation_count: usize) {
    let mut scheduler: Scheduler<Tween<f64>> = Scheduler::new();

    for index in 0..animation_count {
        let start = index as f64;
        let tween = Tween::new(
            start,
            start + 100.0,
            AnimationConfig::new(1_000_000_000.0),
        )
        .with_ease(Ease::Linear);

        if let Err(error) = scheduler.add(tween) {
            eprintln!("could not register benchmark animation: {error}");
            return;
        }
    }

    scheduler.play_all(0.0);

    let started = Instant::now();
    for frame in 0..FRAME_COUNT {
        let timestamp = black_box(frame as f64 * (1_000.0 / 60.0));
        black_box(scheduler.tick(timestamp, |_, sample| {
            black_box(sample);
        }));
    }
    let elapsed = started.elapsed();

    let total_samples = FRAME_COUNT as u128 * animation_count as u128;
    let nanos_per_frame = elapsed.as_nanos() as f64 / FRAME_COUNT as f64;
    let nanos_per_animation = elapsed.as_nanos() as f64 / total_samples as f64;

    println!(
        "animations={animation_count:>5} frames={FRAME_COUNT:>4} \
         ns/frame={nanos_per_frame:>12.2} ns/animation={nanos_per_animation:>9.2}"
    );
}

fn main() {
    println!("KATANG scheduler tick baseline (release profile)");
    println!("Results are machine-specific; no pass/fail threshold is applied.");

    for animation_count in ANIMATION_COUNTS {
        benchmark_tick(animation_count);
    }
}

//! Dependency-free scheduler tick microbenchmark.
//!
//! Run with:
//! `cargo bench -p katang-scheduler --bench tick`
//!
//! Results are observational baselines, not CI thresholds. Compare runs on the
//! same machine, toolchain, power profile, and build configuration.

use std::hint::black_box;
use std::time::{Duration, Instant};

use katang_core::AnimationConfig;
use katang_easing::Ease;
use katang_scheduler::Scheduler;
use katang_tween::Tween;

const FRAME_COUNT: u64 = 1_000;
const ANIMATION_COUNTS: [usize; 3] = [100, 1_000, 10_000];
const MEASURED_RUNS: usize = 5;

fn run_tick(animation_count: usize) -> Option<Duration> {
    let mut scheduler: Scheduler<Tween<f64>> = Scheduler::new();

    for index in 0..animation_count {
        let start = index as f64;
        let tween = Tween::new(start, start + 100.0, AnimationConfig::new(1_000_000_000.0))
            .with_ease(Ease::Linear);

        if let Err(error) = scheduler.add(tween) {
            eprintln!("could not register benchmark animation: {error}");
            return None;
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
    Some(started.elapsed())
}

fn benchmark_tick(animation_count: usize) -> bool {
    if run_tick(animation_count).is_none() {
        return false;
    }
    let mut durations = Vec::with_capacity(MEASURED_RUNS);

    for _ in 0..MEASURED_RUNS {
        let Some(elapsed) = run_tick(animation_count) else {
            return false;
        };
        durations.push(elapsed);
    }

    durations.sort_unstable();
    let median = durations[MEASURED_RUNS / 2];
    let total_samples = FRAME_COUNT as u128 * animation_count as u128;
    let nanos_per_frame = median.as_nanos() as f64 / FRAME_COUNT as f64;
    let nanos_per_animation = median.as_nanos() as f64 / total_samples as f64;

    println!(
        "animations={animation_count:>5} frames={FRAME_COUNT:>4} \
         median_ns/frame={nanos_per_frame:>12.2} median_ns/animation={nanos_per_animation:>9.2}"
    );
    true
}

fn main() -> std::process::ExitCode {
    println!("KATANG scheduler tick baseline (release profile)");
    println!("One warm-up run, then median of {MEASURED_RUNS} measured runs.");
    println!("Results are machine-specific; no pass/fail threshold is applied.");

    for animation_count in ANIMATION_COUNTS {
        if !benchmark_tick(animation_count) {
            return std::process::ExitCode::FAILURE;
        }
    }

    std::process::ExitCode::SUCCESS
}

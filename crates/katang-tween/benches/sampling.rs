//! Dependency-free typed tween and interpolation performance baseline.
//!
//! Run with:
//! `cargo bench -p katang-tween --bench sampling`
//!
//! Results are machine-specific observations, not CI thresholds.

use std::hint::black_box;
use std::time::{Duration, Instant};

use katang_core::AnimationConfig;
use katang_easing::Ease;
use katang_interpolate::{Interpolate, Point2};
use katang_tween::Tween;

const SAMPLE_COUNT: u64 = 100_000;
const DURATION_MS: f64 = SAMPLE_COUNT as f64;
const MEASURED_RUNS: usize = 5;

fn report(name: &str, durations: &mut [Duration]) {
    durations.sort_unstable();
    let median = durations[MEASURED_RUNS / 2];
    let nanos_per_sample = median.as_nanos() as f64 / SAMPLE_COUNT as f64;
    println!("{name:<24} samples={SAMPLE_COUNT:>7} median_ns/sample={nanos_per_sample:>10.2}");
}

fn run_scalar_interpolation() -> Duration {
    let started = Instant::now();
    for sample in 0..SAMPLE_COUNT {
        let progress = black_box(sample as f64 / SAMPLE_COUNT as f64);
        black_box(f64::interpolate(0.0, 100.0, progress));
    }
    started.elapsed()
}

fn run_point_interpolation() -> Duration {
    let from = Point2 { x: 0.0, y: 10.0 };
    let to = Point2 { x: 100.0, y: 210.0 };
    let started = Instant::now();
    for sample in 0..SAMPLE_COUNT {
        let progress = black_box(sample as f64 / SAMPLE_COUNT as f64);
        black_box(Point2::interpolate(from, to, progress));
    }
    started.elapsed()
}

fn run_scalar_tween() -> Duration {
    let mut tween =
        Tween::new(0.0_f64, 100.0, AnimationConfig::new(DURATION_MS)).with_ease(Ease::OutCubic);
    tween.play(0.0);

    let started = Instant::now();
    for sample in 0..SAMPLE_COUNT {
        black_box(tween.tick(black_box(sample as f64)));
    }
    started.elapsed()
}

fn run_point_tween() -> Duration {
    let mut tween = Tween::new(
        Point2 { x: 0.0, y: 10.0 },
        Point2 { x: 100.0, y: 210.0 },
        AnimationConfig::new(DURATION_MS),
    )
    .with_ease(Ease::OutCubic);
    tween.play(0.0);

    let started = Instant::now();
    for sample in 0..SAMPLE_COUNT {
        black_box(tween.tick(black_box(sample as f64)));
    }
    started.elapsed()
}

fn benchmark(name: &str, run: fn() -> Duration) {
    let _ = run();
    let mut durations = Vec::with_capacity(MEASURED_RUNS);

    for _ in 0..MEASURED_RUNS {
        durations.push(run());
    }

    report(name, &mut durations);
}

fn main() {
    println!("KATANG typed sampling baseline (release profile)");
    println!("One warm-up run, then median of {MEASURED_RUNS} measured runs.");
    println!("Results are machine-specific; no pass/fail threshold is applied.");

    benchmark("scalar interpolation", run_scalar_interpolation);
    benchmark("Point2 interpolation", run_point_interpolation);
    benchmark("scalar tween sampling", run_scalar_tween);
    benchmark("Point2 tween sampling", run_point_tween);
}

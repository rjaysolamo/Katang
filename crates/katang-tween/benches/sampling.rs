//! Dependency-free typed tween and interpolation performance baseline.
//!
//! Run with:
//! `cargo bench -p katang-tween --bench sampling`
//!
//! Results are machine-specific observations, not CI thresholds.

use std::hint::black_box;
use std::time::Instant;

use katang_core::AnimationConfig;
use katang_easing::Ease;
use katang_interpolate::{Interpolate, Point2};
use katang_tween::Tween;

const SAMPLE_COUNT: u64 = 100_000;
const DURATION_MS: f64 = SAMPLE_COUNT as f64;

fn report(name: &str, elapsed: std::time::Duration) {
    let nanos_per_sample = elapsed.as_nanos() as f64 / SAMPLE_COUNT as f64;
    println!("{name:<24} samples={SAMPLE_COUNT:>7} ns/sample={nanos_per_sample:>10.2}");
}

fn benchmark_scalar_interpolation() {
    let started = Instant::now();
    for sample in 0..SAMPLE_COUNT {
        let progress = black_box(sample as f64 / SAMPLE_COUNT as f64);
        black_box(f64::interpolate(0.0, 100.0, progress));
    }
    report("scalar interpolation", started.elapsed());
}

fn benchmark_point_interpolation() {
    let from = Point2 { x: 0.0, y: 10.0 };
    let to = Point2 { x: 100.0, y: 210.0 };
    let started = Instant::now();
    for sample in 0..SAMPLE_COUNT {
        let progress = black_box(sample as f64 / SAMPLE_COUNT as f64);
        black_box(Point2::interpolate(from, to, progress));
    }
    report("Point2 interpolation", started.elapsed());
}

fn benchmark_scalar_tween() {
    let mut tween = Tween::new(
        0.0_f64,
        100.0,
        AnimationConfig::new(DURATION_MS),
    )
    .with_ease(Ease::OutCubic);
    tween.play(0.0);

    let started = Instant::now();
    for sample in 0..SAMPLE_COUNT {
        black_box(tween.tick(black_box(sample as f64)));
    }
    report("scalar tween sampling", started.elapsed());
}

fn benchmark_point_tween() {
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
    report("Point2 tween sampling", started.elapsed());
}

fn main() {
    println!("KATANG typed sampling baseline (release profile)");
    println!("Results are machine-specific; no pass/fail threshold is applied.");

    benchmark_scalar_interpolation();
    benchmark_point_interpolation();
    benchmark_scalar_tween();
    benchmark_point_tween();
}

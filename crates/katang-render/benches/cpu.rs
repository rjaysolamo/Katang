//! Dependency-free CPU renderer throughput baseline.
//!
//! Run with:
//! `cargo bench -p katang-render --bench cpu`
//!
//! Results are machine-specific observations, not CI thresholds.

use std::hint::black_box;
use std::time::{Duration, Instant};

use katang_render::{CpuRenderer, DrawCommand, Rect, RenderBackend, RenderFrame, RenderSize};
use katang_visual::Color;

const FRAME_COUNT: u64 = 120;
const RECTANGLE_COUNTS: [usize; 3] = [10, 100, 500];
const TARGET: RenderSize = RenderSize::new(640, 360);
const MEASURED_RUNS: usize = 5;

fn run_render(rectangle_count: usize) -> Option<Duration> {
    let mut renderer = match CpuRenderer::new(TARGET) {
        Ok(renderer) => renderer,
        Err(error) => {
            eprintln!("could not create CPU render target: {error}");
            return None;
        }
    };

    let mut frame = RenderFrame::new();
    frame.push(DrawCommand::Clear(Color::new(0.04, 0.06, 0.1, 1.0)));

    for index in 0..rectangle_count {
        let column = index % 25;
        let row = index / 25;
        let color = Color::new(
            (index % 7) as f64 / 7.0,
            (index % 11) as f64 / 11.0,
            (index % 13) as f64 / 13.0,
            0.65,
        );
        frame.push(DrawCommand::FillRect {
            rect: Rect::new((column * 24) as f64, (row * 16) as f64, 24.0, 24.0),
            color,
        });
    }

    let started = Instant::now();
    for _ in 0..FRAME_COUNT {
        match black_box(renderer.render(black_box(&frame))) {
            Ok(output) => {
                black_box(output.pixels().len());
            }
            Err(error) => {
                eprintln!("CPU render failed: {error}");
                return None;
            }
        }
    }
    Some(started.elapsed())
}

fn benchmark_render(rectangle_count: usize) -> bool {
    if run_render(rectangle_count).is_none() {
        return false;
    }
    let mut durations = Vec::with_capacity(MEASURED_RUNS);

    for _ in 0..MEASURED_RUNS {
        let Some(elapsed) = run_render(rectangle_count) else {
            return false;
        };
        durations.push(elapsed);
    }

    durations.sort_unstable();
    let median = durations[MEASURED_RUNS / 2];
    let nanos_per_frame = median.as_nanos() as f64 / FRAME_COUNT as f64;

    println!(
        "rectangles={rectangle_count:>4} frames={FRAME_COUNT:>3} median_ns/frame={nanos_per_frame:>12.2}"
    );
    true
}

fn main() -> std::process::ExitCode {
    println!("KATANG CPU renderer baseline (release profile)");
    println!("Target: 640x360; one warm-up run, then median of {MEASURED_RUNS} measured runs.");
    println!("Results are machine-specific; no pass/fail threshold applies.");

    for rectangle_count in RECTANGLE_COUNTS {
        if !benchmark_render(rectangle_count) {
            return std::process::ExitCode::FAILURE;
        }
    }

    std::process::ExitCode::SUCCESS
}

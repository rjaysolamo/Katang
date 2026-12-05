//! Dependency-free CPU renderer throughput baseline.
//!
//! Run with:
//! `cargo bench -p katang-render --bench cpu`
//!
//! Results are machine-specific observations, not CI thresholds.

use std::hint::black_box;
use std::time::Instant;

use katang_render::{CpuRenderer, DrawCommand, Rect, RenderBackend, RenderFrame, RenderSize};
use katang_visual::Color;

const FRAME_COUNT: u64 = 120;
const RECTANGLE_COUNTS: [usize; 3] = [10, 100, 500];
const TARGET: RenderSize = RenderSize::new(640, 360);

fn benchmark_render(rectangle_count: usize) {
    let mut renderer = match CpuRenderer::new(TARGET) {
        Ok(renderer) => renderer,
        Err(error) => {
            eprintln!("could not create CPU render target: {error}");
            return;
        }
    };

    let mut frame = RenderFrame::new();
    frame.push(DrawCommand::Clear(Color::new(0.04, 0.06, 0.1, 1.0)));

    for index in 0..rectangle_count {
        let column = index % 20;
        let row = index / 20;
        let color = Color::new(
            (index % 7) as f64 / 7.0,
            (index % 11) as f64 / 11.0,
            (index % 13) as f64 / 13.0,
            0.65,
        );
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(
                (column * 24) as f64,
                (row * 16) as f64,
                24.0,
                24.0,
            ),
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
                return;
            }
        }
    }
    let elapsed = started.elapsed();
    let nanos_per_frame = elapsed.as_nanos() as f64 / FRAME_COUNT as f64;

    println!(
        "rectangles={rectangle_count:>4} frames={FRAME_COUNT:>3} ns/frame={nanos_per_frame:>12.2}"
    );
}

fn main() {
    println!("KATANG CPU renderer baseline (release profile)");
    println!("Target: 640x360; results are machine-specific; no pass/fail threshold applies.");

    for rectangle_count in RECTANGLE_COUNTS {
        benchmark_render(rectangle_count);
    }
}

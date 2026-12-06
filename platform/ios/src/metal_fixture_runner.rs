//! Reusable on-device fixtures for byte-for-byte Metal/CPU compositing validation.
//!
//! This synchronous runner is diagnostic-only. It acquires a fresh drawable,
//! target pair, and command buffer for each fixture, then waits for GPU
//! readback before proceeding to the next case.

use crate::metal_context::{MetalContext, MetalContextError};
use crate::metal_pipeline::MetalPipeline;
use crate::metal_readback::{validate_frame, MetalParityError, PixelMismatch};
use crate::metal_surface::MetalSurface;
use crate::metal_targets::{MetalCompositingTargets, MetalTargetsError};
use katang_render::{DrawCommand, Pixel, Rect, RenderFrame, RenderSize};
use katang_visual::Color;
use std::fmt;

/// Errors that prevent a device fixture run from completing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalFixtureRunnerError {
    /// The requested physical-pixel dimensions are zero.
    EmptyTarget,
    /// The host-owned layer could not provide a drawable for a fixture.
    DrawableUnavailable,
    /// Metal could not create a command buffer.
    Context(MetalContextError),
    /// Metal could not allocate the fixture's ping-pong textures.
    Targets(MetalTargetsError),
    /// A fixture failed during preparation, rendering, encoding, or readback.
    Parity(MetalParityError),
}

impl fmt::Display for MetalFixtureRunnerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Metal compositing fixture runner failed: {self:?}")
    }
}

impl std::error::Error for MetalFixtureRunnerError {}

/// Result of one deterministic CPU/Metal fixture comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetalFixtureResult {
    /// Stable fixture identifier.
    pub name: &'static str,
    /// Every byte-level mismatch, in row-major order.
    pub mismatches: Vec<PixelMismatch>,
}

impl MetalFixtureResult {
    /// Returns true when the Metal readback exactly matches the CPU reference.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.mismatches.is_empty()
    }
}

/// Runs all deterministic compositing fixtures against the CPU reference.
///
/// The host must configure the attached layer's drawable size to exactly
/// `size` physical pixels before calling this function. The host remains
/// responsible for serializing access to the context and surface. Each fixture
/// is synchronous and commits its own command buffer; do not call this from a
/// production frame loop.
///
/// A returned result with mismatches is a completed test failure, not a runner
/// error. A runner error means a fixture could not be executed or read back.
pub fn run_compositing_fixtures(
    context: &MetalContext,
    pipeline: &MetalPipeline,
    surface: &MetalSurface,
    size: RenderSize,
) -> Result<Vec<MetalFixtureResult>, MetalFixtureRunnerError> {
    if size.width == 0 || size.height == 0 {
        return Err(MetalFixtureRunnerError::EmptyTarget);
    }

    let fixtures = fixture_frames(size);
    let mut results = Vec::with_capacity(fixtures.len());

    for (name, frame) in fixtures {
        let drawable = surface
            .acquire_drawable()
            .ok_or(MetalFixtureRunnerError::DrawableUnavailable)?;
        let mut targets = MetalCompositingTargets::new(
            context.device(),
            size.width,
            size.height,
        )
        .map_err(MetalFixtureRunnerError::Targets)?;
        let command_buffer = context
            .create_command_buffer()
            .map_err(MetalFixtureRunnerError::Context)?;
        let mismatches = validate_frame(
            context.device(),
            &command_buffer,
            pipeline,
            &frame,
            &mut targets,
            &drawable,
        )
        .map_err(MetalFixtureRunnerError::Parity)?;

        results.push(MetalFixtureResult { name, mismatches });
    }

    Ok(results)
}

fn fixture_frames(size: RenderSize) -> Vec<(&'static str, RenderFrame)> {
    let transparent = Pixel::default();
    let blue = Pixel {
        red: 20,
        green: 100,
        blue: 240,
        alpha: 128,
    };
    let source = Pixel {
        red: 200,
        green: 40,
        blue: 10,
        alpha: 128,
    };

    vec![
        (
            "transparent-over-transparent",
            frame(&[
                DrawCommand::Clear(color(transparent)),
                fill(size, transparent),
            ]),
        ),
        (
            "translucent-over-transparent",
            frame(&[
                DrawCommand::Clear(color(transparent)),
                fill(size, source),
            ]),
        ),
        (
            "translucent-over-translucent",
            frame(&[DrawCommand::Clear(color(blue)), fill(size, source)]),
        ),
        (
            "opaque-over-translucent",
            frame(&[
                DrawCommand::Clear(color(blue)),
                fill(
                    size,
                    Pixel {
                        alpha: 255,
                        ..source
                    },
                ),
            ]),
        ),
        (
            "repeated-translucent-fills",
            frame(&[
                DrawCommand::Clear(color(Pixel {
                    red: 17,
                    green: 99,
                    blue: 201,
                    alpha: 73,
                })),
                fill(
                    size,
                    Pixel {
                        red: 220,
                        green: 30,
                        blue: 80,
                        alpha: 96,
                    },
                ),
                fill(
                    size,
                    Pixel {
                        red: 12,
                        green: 210,
                        blue: 150,
                        alpha: 144,
                    },
                ),
            ]),
        ),
        (
            "clear-between-fills",
            frame(&[
                fill(
                    size,
                    Pixel {
                        red: 255,
                        green: 0,
                        blue: 0,
                        alpha: 128,
                    },
                ),
                DrawCommand::Clear(color(Pixel {
                    red: 0,
                    green: 0,
                    blue: 255,
                    alpha: 64,
                })),
                fill(
                    size,
                    Pixel {
                        red: 0,
                        green: 255,
                        blue: 0,
                        alpha: 128,
                    },
                ),
            ]),
        ),
        (
            "zero-alpha-output",
            frame(&[
                DrawCommand::Clear(color(transparent)),
                fill(
                    size,
                    Pixel {
                        red: 255,
                        green: 128,
                        blue: 64,
                        alpha: 0,
                    },
                ),
            ]),
        ),
        (
            "low-alpha-rounding-boundary",
            frame(&[
                DrawCommand::Clear(color(Pixel {
                    red: 4,
                    green: 5,
                    blue: 6,
                    alpha: 127,
                })),
                fill(
                    size,
                    Pixel {
                        red: 1,
                        green: 2,
                        blue: 3,
                        alpha: 1,
                    },
                ),
            ]),
        ),
    ]
}

fn frame(commands: &[DrawCommand]) -> RenderFrame {
    let mut frame = RenderFrame::new();
    for command in commands {
        frame.push(*command);
    }
    frame
}

fn fill(size: RenderSize, pixel: Pixel) -> DrawCommand {
    DrawCommand::FillRect {
        rect: Rect::new(0.0, 0.0, f64::from(size.width), f64::from(size.height)),
        color: color(pixel),
    }
}

fn color(pixel: Pixel) -> Color {
    Color::new(
        f64::from(pixel.red) / 255.0,
        f64::from(pixel.green) / 255.0,
        f64::from(pixel.blue) / 255.0,
        f64::from(pixel.alpha) / 255.0,
    )
}

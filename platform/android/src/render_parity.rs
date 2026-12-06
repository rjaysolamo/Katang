//! CPU/GPU pixel parity fixtures and comparison helpers.

use katang_render::{
    CpuRenderer, DrawCommand, Pixel, Rect, RenderBackend, RenderError, RenderFrame, RenderSize,
};
use katang_visual::Color;

/// A deterministic frame used to compare the Android GLES backend with the CPU oracle.
#[derive(Debug, Clone)]
pub struct ParityCase {
    /// Stable name for reports and device-test logs.
    pub name: &'static str,
    /// Target dimensions in physical pixels.
    pub size: RenderSize,
    /// Commands submitted to both renderers.
    pub frame: RenderFrame,
}

/// Pixel comparison results for one parity case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParityReport {
    /// Number of pixels compared.
    pub compared_pixels: usize,
    /// Pixels whose largest channel difference exceeded the tolerance.
    pub mismatched_pixels: usize,
    /// Largest absolute difference found in any RGBA channel.
    pub max_channel_delta: u8,
}

impl ParityReport {
    /// Returns true when every pixel is within the requested channel tolerance.
    #[must_use]
    pub const fn matches(self) -> bool {
        self.mismatched_pixels == 0
    }
}

/// Result for one named parity scenario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParityResult {
    /// Stable scenario name.
    pub name: &'static str,
    /// Per-channel comparison statistics.
    pub report: ParityReport,
}

/// Errors returned while preparing or comparing a parity case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParityError {
    /// The CPU reference renderer rejected the target or frame.
    Reference(RenderError),
    /// The result buffer could not reserve storage.
    AllocationFailed,
    /// The GPU output did not contain exactly one pixel per target pixel.
    PixelCountMismatch {
        /// Number of pixels produced by the CPU reference.
        expected: usize,
        /// Number of pixels returned by the GPU.
        actual: usize,
    },
}

impl std::fmt::Display for ParityError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reference(error) => std::fmt::Display::fmt(error, formatter),
            Self::AllocationFailed => formatter.write_str("parity result allocation failed"),
            Self::PixelCountMismatch { expected, actual } => {
                write!(
                    formatter,
                    "pixel count mismatch: expected {expected}, got {actual}"
                )
            }
        }
    }
}

impl std::error::Error for ParityError {}

/// Builds deterministic coverage, clipping, and blending cases for a target size.
#[must_use]
pub fn standard_parity_cases(size: RenderSize) -> Vec<ParityCase> {
    let mut fractional = RenderFrame::new();
    fractional.push(DrawCommand::Clear(Color::BLACK));
    fractional.push(DrawCommand::FillRect {
        rect: Rect::new(1.25, 1.5, 3.5, 2.75),
        color: Color::new(0.2, 0.7, 1.0, 1.0),
    });

    let mut alpha = RenderFrame::new();
    alpha.push(DrawCommand::Clear(Color::new(0.0, 0.0, 1.0, 1.0)));
    alpha.push(DrawCommand::FillRect {
        rect: Rect::new(0.0, 0.0, f64::from(size.width), f64::from(size.height)),
        color: Color::new(1.0, 0.0, 0.0, 0.5),
    });

    let mut clipped = RenderFrame::new();
    clipped.push(DrawCommand::Clear(Color::BLACK));
    clipped.push(DrawCommand::FillRect {
        rect: Rect::new(-2.0, -1.0, 6.0, 5.0),
        color: Color::new(0.0, 1.0, 0.0, 1.0),
    });

    let mut edges = RenderFrame::new();
    edges.push(DrawCommand::Clear(Color::BLACK));
    edges.push(DrawCommand::FillRect {
        rect: Rect::new(0.5, 0.5, 2.0, 2.0),
        color: Color::WHITE,
    });

    vec![
        ParityCase {
            name: "fractional-rectangle",
            size,
            frame: fractional,
        },
        ParityCase {
            name: "alpha-blending",
            size,
            frame: alpha,
        },
        ParityCase {
            name: "target-clipping",
            size,
            frame: clipped,
        },
        ParityCase {
            name: "pixel-edge-coverage",
            size,
            frame: edges,
        },
    ]
}

/// Compares GPU pixels against the deterministic CPU reference output.
pub fn compare_to_cpu(
    size: RenderSize,
    frame: &RenderFrame,
    gpu_pixels: &[Pixel],
    tolerance: u8,
) -> Result<ParityReport, ParityError> {
    let mut renderer = CpuRenderer::new(size).map_err(ParityError::Reference)?;
    let reference = renderer.render(frame).map_err(ParityError::Reference)?;
    let expected = reference.pixels();
    if expected.len() != gpu_pixels.len() {
        return Err(ParityError::PixelCountMismatch {
            expected: expected.len(),
            actual: gpu_pixels.len(),
        });
    }

    let mut report = ParityReport {
        compared_pixels: expected.len(),
        mismatched_pixels: 0,
        max_channel_delta: 0,
    };
    for (cpu, gpu) in expected.iter().zip(gpu_pixels) {
        let delta = [
            cpu.red.abs_diff(gpu.red),
            cpu.green.abs_diff(gpu.green),
            cpu.blue.abs_diff(gpu.blue),
            cpu.alpha.abs_diff(gpu.alpha),
        ];
        let pixel_delta = delta.into_iter().max().map_or(0, |value| value);
        report.max_channel_delta = report.max_channel_delta.max(pixel_delta);
        if pixel_delta > tolerance {
            report.mismatched_pixels += 1;
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::{compare_to_cpu, standard_parity_cases, ParityError};
    use katang_render::{CpuRenderer, Pixel, RenderBackend, RenderSize};

    #[test]
    fn provides_all_required_parity_scenarios() {
        let cases = standard_parity_cases(RenderSize::new(8, 8));
        assert_eq!(cases.len(), 4);
        assert_eq!(
            cases.iter().map(|case| case.name).collect::<Vec<_>>(),
            [
                "fractional-rectangle",
                "alpha-blending",
                "target-clipping",
                "pixel-edge-coverage",
            ]
        );
    }

    #[test]
    fn accepts_identical_cpu_reference_pixels() {
        let case = &standard_parity_cases(RenderSize::new(8, 8))[0];
        let mut cpu = CpuRenderer::new(case.size).expect("valid target");
        let pixels = cpu
            .render(&case.frame)
            .expect("CPU render")
            .pixels()
            .to_vec();
        let report =
            compare_to_cpu(case.size, &case.frame, &pixels, 0).expect("matching pixel count");
        assert!(report.matches());
    }

    #[test]
    fn applies_channel_tolerance_and_reports_maximum_delta() {
        let case = &standard_parity_cases(RenderSize::new(1, 1))[1];
        let mut cpu = CpuRenderer::new(case.size).expect("valid target");
        let mut gpu_pixels = cpu
            .render(&case.frame)
            .expect("CPU render")
            .pixels()
            .to_vec();
        let pixel = gpu_pixels.first_mut().expect("one-pixel target");
        pixel.red = if pixel.red < u8::MAX {
            pixel.red + 1
        } else {
            pixel.red - 1
        };

        let within_tolerance =
            compare_to_cpu(case.size, &case.frame, &gpu_pixels, 1).expect("matching pixel count");
        assert!(within_tolerance.matches());
        assert_eq!(within_tolerance.max_channel_delta, 1);

        let outside_tolerance =
            compare_to_cpu(case.size, &case.frame, &gpu_pixels, 0).expect("matching pixel count");
        assert!(!outside_tolerance.matches());
        assert_eq!(outside_tolerance.mismatched_pixels, 1);
    }

    #[test]
    fn rejects_gpu_output_with_wrong_pixel_count() {
        let case = &standard_parity_cases(RenderSize::new(1, 1))[0];
        assert_eq!(
            compare_to_cpu(case.size, &case.frame, &[], 0),
            Err(ParityError::PixelCountMismatch {
                expected: 1,
                actual: 0
            })
        );
    }
}

//! Translation from shared render frames to Android GLES 3 commands.

use katang_render::{DrawCommand, Pixel, RenderFrame};

use super::gles_readback::{read_pixels, GlesReadbackError};
use super::gles_renderer::{GlesRenderer, GlesRendererError};
use super::render_validation::is_valid_rect;
use super::render_parity::{compare_to_cpu, standard_parity_cases, ParityError, ParityResult};

/// Errors returned by the on-device CPU/GPU parity suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlesParityError {
    /// GLES framebuffer readback failed.
    Readback(GlesReadbackError),
    /// The CPU reference could not render or compare the frame.
    Comparison(ParityError),
}

impl std::fmt::Display for GlesParityError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Readback(error) => std::fmt::Display::fmt(error, formatter),
            Self::Comparison(error) => std::fmt::Display::fmt(error, formatter),
        }
    }
}

impl std::error::Error for GlesParityError {}

impl GlesRenderer {
    /// Runs the standard CPU/GPU parity fixtures on this renderer's current target.
    ///
    /// This diagnostic suite performs synchronous framebuffer readback for
    /// every case. Run it from a dedicated validation flow, never from a
    /// Choreographer callback. A report with mismatched pixels indicates that
    /// the GPU output exceeded the supplied per-channel tolerance.
    pub fn run_parity_suite(
        &mut self,
        tolerance: u8,
    ) -> Result<Vec<ParityResult>, GlesParityError> {
        let cases = standard_parity_cases(self.size());
        let mut results = Vec::new();
        results
            .try_reserve_exact(cases.len())
            .map_err(|_| GlesParityError::Comparison(ParityError::Reference(
                katang_render::RenderError::TargetTooLarge,
            )))?;
        for case in cases {
            let gpu_pixels = self
                .render_frame_with_readback(&case.frame)
                .map_err(GlesParityError::Readback)?;
            let report = compare_to_cpu(case.size, &case.frame, &gpu_pixels, tolerance)
                .map_err(GlesParityError::Comparison)?;
            results.push(ParityResult {
                name: case.name,
                report,
            });
        }
        Ok(results)
    }

    /// Executes one complete renderer-independent frame and presents it once.
    ///
    /// All command geometry is validated before any GLES command is issued, so
    /// malformed frames cannot partially modify the current back buffer.
    /// Commands retain their original submission order.
    pub fn render_frame(&mut self, frame: &RenderFrame) -> Result<(), GlesRendererError> {
        validate_frame(frame)?;
        let submission = self
            .lifecycle
            .begin_submission()
            .map_err(GlesRendererError::Lifecycle)?;
        let result = execute_commands(self, frame).and_then(|()| self.present());
        self.lifecycle
            .complete_submission(submission)
            .map_err(GlesRendererError::Lifecycle)?;
        result
    }

    /// Executes a frame, reads the rendered back buffer, then presents it.
    ///
    /// This diagnostic path calls glReadPixels, which synchronizes GPU work
    /// and may block the calling thread. Do not call it from a Choreographer
    /// callback or use it as evidence of non-blocking frame submission.
    /// Returned pixels are tightly packed row-major RGBA with a top-left origin.
    pub fn render_frame_with_readback(
        &mut self,
        frame: &RenderFrame,
    ) -> Result<Vec<Pixel>, GlesReadbackError> {
        validate_frame(frame).map_err(GlesReadbackError::Renderer)?;
        let submission = self
            .lifecycle
            .begin_submission()
            .map_err(|error| GlesReadbackError::Renderer(GlesRendererError::Lifecycle(error)))?;
        let result = (|| {
            execute_commands(self, frame).map_err(GlesReadbackError::Renderer)?;
            let pixels = read_pixels(self.size())?;
            self.present().map_err(GlesReadbackError::Renderer)?;
            Ok(pixels)
        })();
        self.lifecycle
            .complete_submission(submission)
            .map_err(|error| GlesReadbackError::Renderer(GlesRendererError::Lifecycle(error)))?;
        result
    }
}

fn validate_frame(frame: &RenderFrame) -> Result<(), GlesRendererError> {
    for command in frame.commands() {
        if let DrawCommand::FillRect { rect, .. } = command {
            if !is_valid_rect(*rect) {
                return Err(GlesRendererError::InvalidGeometry);
            }
        }
    }
    Ok(())
}

fn execute_commands(
    renderer: &mut GlesRenderer,
    frame: &RenderFrame,
) -> Result<(), GlesRendererError> {
    for command in frame.commands() {
        match *command {
            DrawCommand::Clear(color) => renderer.clear(color)?,
            DrawCommand::FillRect { rect, color } => renderer.fill_rect(rect, color)?,
        }
    }
    Ok(())
}

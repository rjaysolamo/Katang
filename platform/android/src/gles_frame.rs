//! Translation from shared render frames to Android GLES 3 commands.

use katang_render::{DrawCommand, Pixel, RenderFrame};

use super::gles_readback::{read_pixels, GlesReadbackError};
use super::gles_renderer::{GlesRenderer, GlesRendererError};
use super::render_validation::is_valid_rect;

impl GlesRenderer {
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

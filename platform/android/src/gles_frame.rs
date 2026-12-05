//! Translation from shared render frames to Android GLES 3 commands.

use katang_render::{DrawCommand, RenderFrame};

use super::gles_renderer::{GlesRenderer, GlesRendererError};
use super::render_validation::is_valid_rect;

impl GlesRenderer {
    /// Executes one complete renderer-independent frame and presents it once.
    ///
    /// All command geometry is validated before any GLES command is issued, so
    /// malformed frames cannot partially modify the current back buffer.
    /// Commands retain their original submission order.
    pub fn render_frame(&mut self, frame: &RenderFrame) -> Result<(), GlesRendererError> {
        for command in frame.commands() {
            if let DrawCommand::FillRect { rect, .. } = command {
                if !is_valid_rect(*rect) {
                    return Err(GlesRendererError::InvalidGeometry);
                }
            }
        }

        let submission = self
            .lifecycle
            .begin_submission()
            .map_err(GlesRendererError::Lifecycle)?;
        let result = (|| {
            for command in frame.commands() {
                match *command {
                    DrawCommand::Clear(color) => self.clear(color)?,
                    DrawCommand::FillRect { rect, color } => self.fill_rect(rect, color)?,
                }
            }
            self.present()
        })();
        self.lifecycle
            .complete_submission(submission)
            .map_err(GlesRendererError::Lifecycle)?;
        result
    }
}

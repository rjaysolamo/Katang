//! Translation from shared render frames to Android GLES 3 commands.

use katang_render::{DrawCommand, RenderFrame};

use super::render_validation::is_valid_rect;

use super::gles_renderer::{GlesRenderer, GlesRendererError};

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

        for command in frame.commands() {
            match *command {
                DrawCommand::Clear(color) => self.clear(color)?,
                DrawCommand::FillRect { rect, color } => self.fill_rect(rect, color)?,
            }
        }

        self.present()
    }
}

fn validate_rect(rect: Rect) -> Result<(), GlesRendererError> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width < 0.0
        || rect.height < 0.0
        || !(rect.x + rect.width).is_finite()
        || !(rect.y + rect.height).is_finite()
    {
        return Err(GlesRendererError::InvalidGeometry);
    }
    Ok(())
}

#![forbid(unsafe_code)]
//! Host-independent translation from Katang draw commands to Canvas 2D operations.
//!
//! This module does not access the DOM or a canvas context. Browser glue applies
//! the returned operations to a host-owned `CanvasRenderingContext2D`.

use katang_render::{DrawCommand, Rect, RenderFrame, RenderSize};
use katang_visual::Color;

/// A normalized RGBA color for a Canvas 2D host adapter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Canvas2DColor {
    /// Red channel in the inclusive range 0..=1.
    pub red: f64,
    /// Green channel in the inclusive range 0..=1.
    pub green: f64,
    /// Blue channel in the inclusive range 0..=1.
    pub blue: f64,
    /// Alpha channel in the inclusive range 0..=1.
    pub alpha: f64,
}

impl From<Color> for Canvas2DColor {
    fn from(color: Color) -> Self {
        Self {
            red: normalized(color.red),
            green: normalized(color.green),
            blue: normalized(color.blue),
            alpha: normalized(color.alpha),
        }
    }
}

/// A validated Canvas 2D operation in submission order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Canvas2DCommand {
    /// Replace the complete canvas with a solid color.
    ///
    /// The host must clear the target before painting this color so the
    /// operation replaces prior pixels rather than alpha-compositing over them.
    Clear {
        /// Replacement color.
        color: Canvas2DColor,
    },
    /// Alpha-composite a filled rectangle using Canvas 2D source-over behavior.
    FillRect {
        /// Rectangle geometry in physical canvas pixels.
        rect: Rect,
        /// Fill color.
        color: Canvas2DColor,
    },
}

/// A translated frame ready for a thin browser-owned Canvas 2D adapter.
#[derive(Debug, Clone, PartialEq)]
pub struct Canvas2DFrame {
    size: RenderSize,
    commands: Vec<Canvas2DCommand>,
}

impl Canvas2DFrame {
    /// Translates a render frame after validating the physical canvas size and geometry.
    ///
    /// The returned commands preserve the original order. This function does
    /// not access browser APIs, allocate a canvas, or perform rendering.
    pub fn translate(frame: &RenderFrame, size: RenderSize) -> Result<Self, Canvas2DError> {
        if size.width == 0 || size.height == 0 {
            return Err(Canvas2DError::EmptyTarget);
        }

        for command in frame.commands() {
            if let DrawCommand::FillRect { rect, .. } = command {
                if !valid_rect(*rect) {
                    return Err(Canvas2DError::InvalidGeometry);
                }
            }
        }

        let mut commands = Vec::new();
        commands
            .try_reserve_exact(frame.commands().len())
            .map_err(|_| Canvas2DError::FrameTooLarge)?;

        for command in frame.commands() {
            let translated = match *command {
                DrawCommand::Clear(color) => Canvas2DCommand::Clear {
                    color: color.into(),
                },
                DrawCommand::FillRect { rect, color } => Canvas2DCommand::FillRect {
                    rect,
                    color: color.into(),
                },
            };
            commands.push(translated);
        }

        Ok(Self { size, commands })
    }

    /// Returns the physical canvas dimensions in pixels.
    #[must_use]
    pub const fn size(&self) -> RenderSize {
        self.size
    }

    /// Returns the translated operations in original submission order.
    #[must_use]
    pub fn commands(&self) -> &[Canvas2DCommand] {
        &self.commands
    }
}

/// Errors returned while translating a frame for Canvas 2D.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Canvas2DError {
    /// A Canvas 2D target must have non-zero physical dimensions.
    EmptyTarget,
    /// A rectangle contains non-finite, negative, or overflowing geometry.
    InvalidGeometry,
    /// The translated command buffer could not reserve its required capacity.
    FrameTooLarge,
}

impl std::fmt::Display for Canvas2DError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyTarget => formatter.write_str("canvas dimensions must be non-zero"),
            Self::InvalidGeometry => {
                formatter.write_str("draw command contains invalid geometry")
            }
            Self::FrameTooLarge => formatter.write_str("canvas command frame is too large"),
        }
    }
}

impl std::error::Error for Canvas2DError {}

fn normalized(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn valid_rect(rect: Rect) -> bool {
    rect.x.is_finite()
        && rect.y.is_finite()
        && rect.width.is_finite()
        && rect.height.is_finite()
        && rect.width >= 0.0
        && rect.height >= 0.0
        && (rect.x + rect.width).is_finite()
        && (rect.y + rect.height).is_finite()
}

#[cfg(test)]
mod tests {
    use super::{Canvas2DColor, Canvas2DCommand, Canvas2DError, Canvas2DFrame};
    use katang_render::{DrawCommand, Rect, RenderFrame, RenderSize};
    use katang_visual::Color;

    #[test]
    fn translates_clear_as_a_replacement_operation() {
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::Clear(Color::new(0.2, 0.4, 0.6, 0.8)));

        let translated =
            Canvas2DFrame::translate(&frame, RenderSize::new(640, 360)).expect("valid frame");

        assert_eq!(translated.size(), RenderSize::new(640, 360));
        assert_eq!(
            translated.commands(),
            &[Canvas2DCommand::Clear {
                color: Canvas2DColor {
                    red: 0.2,
                    green: 0.4,
                    blue: 0.6,
                    alpha: 0.8,
                },
            }]
        );
    }

    #[test]
    fn translates_filled_rectangles_without_changing_order_or_geometry() {
        let rect = Rect::new(10.0, 20.0, 30.0, 40.0);
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::Clear(Color::BLACK));
        frame.push(DrawCommand::FillRect {
            rect,
            color: Color::WHITE,
        });

        let translated =
            Canvas2DFrame::translate(&frame, RenderSize::new(100, 80)).expect("valid frame");

        assert_eq!(
            translated.commands(),
            &[
                Canvas2DCommand::Clear {
                    color: Color::BLACK.into(),
                },
                Canvas2DCommand::FillRect {
                    rect,
                    color: Color::WHITE.into(),
                },
            ]
        );
    }

    #[test]
    fn rejects_zero_sized_canvas_targets() {
        let frame = RenderFrame::new();
        assert_eq!(
            Canvas2DFrame::translate(&frame, RenderSize::new(0, 10)).err(),
            Some(Canvas2DError::EmptyTarget)
        );
        assert_eq!(
            Canvas2DFrame::translate(&frame, RenderSize::new(10, 0)).err(),
            Some(Canvas2DError::EmptyTarget)
        );
    }

    #[test]
    fn rejects_invalid_geometry_before_returning_a_frame() {
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::Clear(Color::BLACK));
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(0.0, 0.0, f64::INFINITY, 10.0),
            color: Color::WHITE,
        });

        assert_eq!(
            Canvas2DFrame::translate(&frame, RenderSize::new(100, 100)).err(),
            Some(Canvas2DError::InvalidGeometry)
        );
    }

    #[test]
    fn empty_frames_translate_without_commands() {
        let frame = RenderFrame::new();
        let translated =
            Canvas2DFrame::translate(&frame, RenderSize::new(1, 1)).expect("valid target");
        assert!(translated.commands().is_empty());
    }
}

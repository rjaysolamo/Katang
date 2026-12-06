//! Host-testable preparation of render commands for the iOS Metal backend.

use katang_render::{DrawCommand, Pixel, Rect, RenderFrame, RenderSize};
use std::fmt;

/// Errors returned while preparing a frame for the Metal backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalPrepareError {
    /// A render target must have non-zero dimensions.
    EmptyTarget,
    /// The target area cannot be represented by the host address space.
    TargetTooLarge,
    /// A draw command contains invalid rectangle geometry.
    InvalidGeometry,
}

impl fmt::Display for MetalPrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTarget => {
                formatter.write_str("Metal render target dimensions must be non-zero")
            }
            Self::TargetTooLarge => formatter.write_str("Metal render target area is too large"),
            Self::InvalidGeometry => {
                formatter.write_str("Metal frame contains invalid rectangle geometry")
            }
        }
    }
}

impl std::error::Error for MetalPrepareError {}

/// One validated operation, retaining its position in the source frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PreparedCommand {
    /// Replace the complete target with an 8-bit straight-alpha color.
    Clear(Pixel),
    /// Alpha-composite a rectangle using CPU-reference channel values.
    FillRect {
        /// Rectangle in top-left-origin pixel coordinates.
        rect: Rect,
        /// Quantized 8-bit straight-alpha color.
        color: Pixel,
    },
}

/// A validated frame ready for backend-specific encoding.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedFrame {
    size: RenderSize,
    commands: Vec<PreparedCommand>,
}

impl PreparedFrame {
    /// Returns the physical-pixel target dimensions.
    #[must_use]
    pub const fn size(&self) -> RenderSize {
        self.size
    }

    /// Returns prepared commands in their original submission order.
    #[must_use]
    pub fn commands(&self) -> &[PreparedCommand] {
        &self.commands
    }
}

/// Validates a frame and quantizes its colors using the CPU renderer's pixel conversion.
pub fn prepare_frame(
    size: RenderSize,
    frame: &RenderFrame,
) -> Result<PreparedFrame, MetalPrepareError> {
    if size.width == 0 || size.height == 0 {
        return Err(MetalPrepareError::EmptyTarget);
    }

    (size.width as usize)
        .checked_mul(size.height as usize)
        .ok_or(MetalPrepareError::TargetTooLarge)?;

    for command in frame.commands() {
        if let DrawCommand::FillRect { rect, .. } = command {
            if !valid_rect(*rect) {
                return Err(MetalPrepareError::InvalidGeometry);
            }
        }
    }

    let mut commands = Vec::new();
    commands
        .try_reserve_exact(frame.commands().len())
        .map_err(|_| MetalPrepareError::TargetTooLarge)?;

    for command in frame.commands() {
        let prepared = match *command {
            DrawCommand::Clear(color) => PreparedCommand::Clear(Pixel::from_color(color)),
            DrawCommand::FillRect { rect, color } => PreparedCommand::FillRect {
                rect,
                color: Pixel::from_color(color),
            },
        };
        commands.push(prepared);
    }

    Ok(PreparedFrame { size, commands })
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
    use super::{prepare_frame, MetalPrepareError, PreparedCommand};
    use katang_render::{DrawCommand, Rect, RenderFrame, RenderSize};
    use katang_visual::Color;

    #[test]
    fn rejects_zero_sized_targets() {
        let frame = RenderFrame::new();
        assert_eq!(
            prepare_frame(RenderSize::new(0, 4), &frame).err(),
            Some(MetalPrepareError::EmptyTarget)
        );
        assert_eq!(
            prepare_frame(RenderSize::new(4, 0), &frame).err(),
            Some(MetalPrepareError::EmptyTarget)
        );
    }

    #[test]
    fn rejects_invalid_geometry_before_preparing_commands() {
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::Clear(Color::WHITE));
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(0.0, 0.0, f64::NAN, 1.0),
            color: Color::BLACK,
        });

        assert_eq!(
            prepare_frame(RenderSize::new(2, 2), &frame).err(),
            Some(MetalPrepareError::InvalidGeometry)
        );
    }

    #[test]
    fn rejects_overflowing_rectangle_edges() {
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(f64::MAX, 0.0, f64::MAX, 1.0),
            color: Color::WHITE,
        });

        assert_eq!(
            prepare_frame(RenderSize::new(2, 2), &frame).err(),
            Some(MetalPrepareError::InvalidGeometry)
        );
    }

    #[test]
    fn preserves_command_order_and_cpu_pixel_quantization() {
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::Clear(Color::new(0.5, 0.0, 1.0, 1.0)));
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(1.0, 2.0, 3.0, 4.0),
            color: Color::new(1.0, 0.0, 0.0, 0.5),
        });

        let prepared = prepare_frame(RenderSize::new(8, 6), &frame).expect("valid frame");
        assert_eq!(prepared.size(), RenderSize::new(8, 6));
        assert_eq!(
            prepared.commands(),
            &[
                PreparedCommand::Clear(katang_render::Pixel {
                    red: 128,
                    green: 0,
                    blue: 255,
                    alpha: 255,
                }),
                PreparedCommand::FillRect {
                    rect: Rect::new(1.0, 2.0, 3.0, 4.0),
                    color: katang_render::Pixel {
                        red: 255,
                        green: 0,
                        blue: 0,
                        alpha: 128,
                    },
                },
            ]
        );
    }
}

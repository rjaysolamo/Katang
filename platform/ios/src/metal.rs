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

/// One Metal vertex containing clip-space position and normalized RGBA color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetalVertex {
    /// Position in Metal clip space.
    pub position: [f32; 2],
    /// Straight-alpha color normalized to the range 0 through 1.
    pub color: [f32; 4],
}

/// Six vertices forming two triangles for a filled rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetalRectVertices {
    /// Triangle-list vertices in top-left, top-right, bottom-left order.
    pub vertices: [MetalVertex; 6],
}

impl MetalRectVertices {
    /// Converts a validated pixel-space rectangle into Metal clip-space vertices.
    ///
    /// The target uses physical pixels and a top-left origin. Rectangle edges
    /// map directly to clip-space edges; rasterization remains responsible for
    /// pixel-center coverage.
    pub fn new(rect: Rect, color: Pixel, size: RenderSize) -> Result<Self, MetalPrepareError> {
        if size.width == 0 || size.height == 0 {
            return Err(MetalPrepareError::EmptyTarget);
        }
        if !valid_rect(rect) {
            return Err(MetalPrepareError::InvalidGeometry);
        }

        let width = size.width as f64;
        let height = size.height as f64;
        let left = (rect.x.clamp(0.0, width) / width * 2.0 - 1.0) as f32;
        let right =
            ((rect.x + rect.width).clamp(0.0, width) / width * 2.0 - 1.0) as f32;
        let top = (1.0 - rect.y.clamp(0.0, height) / height * 2.0) as f32;
        let bottom =
            (1.0 - (rect.y + rect.height).clamp(0.0, height) / height * 2.0) as f32;
        let rgba = [
            f32::from(color.red) / 255.0,
            f32::from(color.green) / 255.0,
            f32::from(color.blue) / 255.0,
            f32::from(color.alpha) / 255.0,
        ];
        let vertex = |position| MetalVertex {
            position,
            color: rgba,
        };

        Ok(Self {
            vertices: [
                vertex([left, top]),
                vertex([right, top]),
                vertex([left, bottom]),
                vertex([left, bottom]),
                vertex([right, top]),
                vertex([right, bottom]),
            ],
        })
    }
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
    use super::{prepare_frame, MetalPrepareError, MetalRectVertices, PreparedCommand};
    use katang_render::{DrawCommand, Pixel, Rect, RenderFrame, RenderSize};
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
                PreparedCommand::Clear(Pixel {
                    red: 128,
                    green: 0,
                    blue: 255,
                    alpha: 255,
                }),
                PreparedCommand::FillRect {
                    rect: Rect::new(1.0, 2.0, 3.0, 4.0),
                    color: Pixel {
                        red: 255,
                        green: 0,
                        blue: 0,
                        alpha: 128,
                    },
                },
            ]
        );
    }

    #[test]
    fn converts_top_left_pixel_coordinates_to_clip_space() {
        let vertices = MetalRectVertices::new(
            Rect::new(0.0, 0.0, 50.0, 25.0),
            Pixel {
                red: 255,
                green: 128,
                blue: 0,
                alpha: 64,
            },
            RenderSize::new(100, 50),
        )
        .expect("valid rectangle");

        assert_eq!(vertices.vertices[0].position, [-1.0, 1.0]);
        assert_eq!(vertices.vertices[1].position, [0.0, 1.0]);
        assert_eq!(vertices.vertices[2].position, [-1.0, 0.0]);
        assert_eq!(vertices.vertices[5].position, [0.0, 0.0]);
        assert_eq!(
            vertices.vertices[0].color,
            [1.0, 128.0 / 255.0, 0.0, 64.0 / 255.0]
        );
    }

    #[test]
    fn clips_off_target_rectangles_before_float_conversion() {
        let vertices = MetalRectVertices::new(
            Rect::new(-f64::MAX, -f64::MAX, f64::MAX, f64::MAX),
            Pixel::default(),
            RenderSize::new(100, 50),
        )
        .expect("finite geometry");
        assert_eq!(vertices.vertices[0].position, [-1.0, 1.0]);
        assert_eq!(vertices.vertices[5].position, [1.0, -1.0]);
    }

    #[test]
    fn converts_bottom_right_edges_and_rejects_invalid_rectangles() {
        let vertices = MetalRectVertices::new(
            Rect::new(50.0, 25.0, 50.0, 25.0),
            Pixel::default(),
            RenderSize::new(100, 50),
        )
        .expect("valid rectangle");
        assert_eq!(vertices.vertices[0].position, [0.0, 0.0]);
        assert_eq!(vertices.vertices[5].position, [1.0, -1.0]);
        assert_eq!(
            MetalRectVertices::new(
                Rect::new(0.0, 0.0, -1.0, 1.0),
                Pixel::default(),
                RenderSize::new(100, 50),
            )
            .err(),
            Some(MetalPrepareError::InvalidGeometry)
        );
    }
}

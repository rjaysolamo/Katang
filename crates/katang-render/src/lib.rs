#![forbid(unsafe_code)]
//! Backend-independent rendering contracts and a deterministic CPU reference renderer.

mod asset;
mod cache;

/// Asset identity, descriptive metadata, and metadata validation errors.
///
/// These types describe resources; loading, decoding, and GPU ownership remain
/// responsibilities of the host or rendering backend.
pub use asset::{AssetDescriptor, AssetId, AssetLoadState, AssetMetadataError};

/// A bounded cache for host-provided asset values.
///
/// The cache accounts for caller-declared payload sizes and manages retention;
/// it does not perform I/O, decoding, or resource creation.
pub use cache::{AssetCache, AssetCacheError, AssetCacheLimits};

use katang_visual::Color;

/// A timestamp supplied by a host's monotonic frame clock, in nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct FrameTimestamp(u64);

impl FrameTimestamp {
    /// Creates a timestamp from monotonic nanoseconds supplied by the host.
    #[must_use]
    pub const fn from_nanos(nanos: u64) -> Self {
        Self(nanos)
    }

    /// Returns the timestamp in nanoseconds.
    #[must_use]
    pub const fn as_nanos(self) -> u64 {
        self.0
    }

    /// Returns elapsed nanoseconds when earlier is not later than this timestamp.
    #[must_use]
    pub const fn elapsed_since(self, earlier: Self) -> Option<u64> {
        self.0.checked_sub(earlier.0)
    }
}

/// A host-driven frame callback contract.
///
/// The host owns the event loop and calls on_frame with monotonic timestamps.
/// Returning true asks the host to schedule another frame.
pub trait FrameDriver {
    /// Receives one host frame timestamp and reports whether another frame is needed.
    fn on_frame(&mut self, timestamp: FrameTimestamp) -> bool;
}

/// Integer dimensions for a render target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSize {
    /// Target width in pixels.
    pub width: u32,
    /// Target height in pixels.
    pub height: u32,
}

impl RenderSize {
    /// Creates a render size.
    #[must_use]
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// A rectangle in pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left coordinate.
    pub x: f64,
    /// Top coordinate.
    pub y: f64,
    /// Rectangle width.
    pub width: f64,
    /// Rectangle height.
    pub height: f64,
}

impl Rect {
    /// Creates a rectangle. Geometry is validated by the renderer.
    #[must_use]
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
            && (self.x + self.width).is_finite()
            && (self.y + self.height).is_finite()
    }
}

/// A command in a renderer-independent frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrawCommand {
    /// Replace the complete target with a solid color.
    Clear(Color),
    /// Alpha-composite a filled rectangle over the target.
    FillRect {
        /// Rectangle geometry in pixel coordinates.
        rect: Rect,
        /// Fill color used for alpha compositing.
        color: Color,
    },
}

/// A sequence of draw commands for one frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RenderFrame {
    commands: Vec<DrawCommand>,
}

impl RenderFrame {
    /// Creates an empty frame.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    /// Appends a command and returns the frame for chaining.
    pub fn push(&mut self, command: DrawCommand) -> &mut Self {
        self.commands.push(command);
        self
    }

    /// Returns the commands in submission order.
    #[must_use]
    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }
}

/// An 8-bit, straight-alpha RGBA pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pixel {
    /// Red channel.
    pub red: u8,
    /// Green channel.
    pub green: u8,
    /// Blue channel.
    pub blue: u8,
    /// Alpha channel.
    pub alpha: u8,
}

impl Pixel {
    /// Converts a normalized visual color to 8-bit channels.
    #[must_use]
    pub fn from_color(color: Color) -> Self {
        Self {
            red: channel(color.red),
            green: channel(color.green),
            blue: channel(color.blue),
            alpha: channel(color.alpha),
        }
    }
}

fn channel(value: f64) -> u8 {
    ((if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }) * 255.0)
        .round() as u8
}

/// A rendered image containing tightly packed row-major RGBA pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedFrame {
    size: RenderSize,
    pixels: Vec<Pixel>,
}

impl RenderedFrame {
    /// Returns the output dimensions.
    #[must_use]
    pub const fn size(&self) -> RenderSize {
        self.size
    }

    /// Returns all pixels in row-major order.
    #[must_use]
    pub fn pixels(&self) -> &[Pixel] {
        &self.pixels
    }

    /// Returns the pixel at (x, y), or None when outside the target.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<Pixel> {
        if x >= self.size.width || y >= self.size.height {
            return None;
        }
        let index = (y as usize)
            .checked_mul(self.size.width as usize)?
            .checked_add(x as usize)?;
        self.pixels.get(index).copied()
    }
}

/// Errors returned by rendering backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    /// A target must have non-zero dimensions.
    EmptyTarget,
    /// The target pixel count overflows the addressable buffer size.
    TargetTooLarge,
    /// A draw command contains non-finite or negative geometry.
    InvalidGeometry,
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyTarget => formatter.write_str("render target dimensions must be non-zero"),
            Self::TargetTooLarge => formatter.write_str("render target is too large to allocate"),
            Self::InvalidGeometry => formatter.write_str("draw command contains invalid geometry"),
        }
    }
}

impl std::error::Error for RenderError {}

/// A backend that renders a complete frame into a target of a fixed size.
pub trait RenderBackend {
    /// Renders the supplied commands and returns the resulting image.
    fn render(&mut self, frame: &RenderFrame) -> Result<&RenderedFrame, RenderError>;
}

/// A deterministic software renderer used as a reference backend and test oracle.
#[derive(Debug, Clone)]
pub struct CpuRenderer {
    output: RenderedFrame,
}

impl CpuRenderer {
    /// Creates a transparent CPU render target.
    pub fn new(size: RenderSize) -> Result<Self, RenderError> {
        if size.width == 0 || size.height == 0 {
            return Err(RenderError::EmptyTarget);
        }
        let pixel_count = (size.width as usize)
            .checked_mul(size.height as usize)
            .ok_or(RenderError::TargetTooLarge)?;
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(pixel_count)
            .map_err(|_| RenderError::TargetTooLarge)?;
        pixels.resize(pixel_count, Pixel::default());
        Ok(Self {
            output: RenderedFrame { size, pixels },
        })
    }

    /// Returns the most recently rendered output.
    #[must_use]
    pub const fn output(&self) -> &RenderedFrame {
        &self.output
    }

    fn clear(&mut self, color: Color) {
        self.output.pixels.fill(Pixel::from_color(color));
    }

    fn fill_rect(&mut self, rect: Rect, color: Color) -> Result<(), RenderError> {
        if !rect.is_valid() {
            return Err(RenderError::InvalidGeometry);
        }
        if rect.width == 0.0 || rect.height == 0.0 {
            return Ok(());
        }

        // GLES rasterizes fragments whose pixel centers lie inside the
        // rectangle. Use the same half-open coverage rule in the CPU oracle.
        let left = (rect.x - 0.5)
            .ceil()
            .max(0.0)
            .min(f64::from(self.output.size.width)) as u32;
        let top = (rect.y - 0.5)
            .ceil()
            .max(0.0)
            .min(f64::from(self.output.size.height)) as u32;
        let right = (rect.x + rect.width - 0.5)
            .ceil()
            .max(0.0)
            .min(f64::from(self.output.size.width)) as u32;
        let bottom = (rect.y + rect.height - 0.5)
            .ceil()
            .max(0.0)
            .min(f64::from(self.output.size.height)) as u32;
        let source = Pixel::from_color(color);

        for y in top..bottom {
            for x in left..right {
                let index = y as usize * self.output.size.width as usize + x as usize;
                self.output.pixels[index] = composite(source, self.output.pixels[index]);
            }
        }
        Ok(())
    }
}

impl RenderBackend for CpuRenderer {
    fn render(&mut self, frame: &RenderFrame) -> Result<&RenderedFrame, RenderError> {
        for command in frame.commands() {
            if let DrawCommand::FillRect { rect, .. } = command {
                if !rect.is_valid() {
                    return Err(RenderError::InvalidGeometry);
                }
            }
        }
        for command in frame.commands() {
            match *command {
                DrawCommand::Clear(color) => self.clear(color),
                DrawCommand::FillRect { rect, color } => self.fill_rect(rect, color)?,
            }
        }
        Ok(&self.output)
    }
}

fn composite(source: Pixel, destination: Pixel) -> Pixel {
    let source_alpha = u32::from(source.alpha);
    let destination_alpha = u32::from(destination.alpha);
    let inverse_source = 255 - source_alpha;
    let output_alpha = source_alpha + (destination_alpha * inverse_source + 127) / 255;
    if output_alpha == 0 {
        return Pixel::default();
    }

    let blend = |source_channel: u8, destination_channel: u8| -> u8 {
        let source_premultiplied = u32::from(source_channel) * source_alpha;
        let destination_premultiplied =
            (u32::from(destination_channel) * destination_alpha * inverse_source + 127) / 255;
        let output_premultiplied = source_premultiplied + destination_premultiplied;
        ((output_premultiplied + output_alpha / 2) / output_alpha).min(255) as u8
    };

    Pixel {
        red: blend(source.red, destination.red),
        green: blend(source.green, destination.green),
        blue: blend(source.blue, destination.blue),
        alpha: output_alpha.min(255) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CpuRenderer, DrawCommand, FrameTimestamp, Rect, RenderBackend, RenderError, RenderFrame,
        RenderSize,
    };
    use katang_visual::Color;

    #[test]
    fn rejects_empty_targets() {
        assert_eq!(
            CpuRenderer::new(RenderSize::new(0, 4)).err(),
            Some(RenderError::EmptyTarget)
        );
        assert_eq!(
            CpuRenderer::new(RenderSize::new(4, 0)).err(),
            Some(RenderError::EmptyTarget)
        );
    }

    #[test]
    fn clears_the_entire_target() {
        let mut renderer = CpuRenderer::new(RenderSize::new(2, 2)).expect("valid target");
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::Clear(Color::new(1.0, 0.0, 0.0, 1.0)));
        let output = renderer.render(&frame).expect("render succeeds");
        assert_eq!(output.pixel(0, 0).expect("inside").red, 255);
        assert_eq!(output.pixel(1, 1).expect("inside").alpha, 255);
    }

    #[test]
    fn clips_rectangles_to_target_bounds() {
        let mut renderer = CpuRenderer::new(RenderSize::new(3, 3)).expect("valid target");
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(-1.0, -1.0, 2.0, 2.0),
            color: Color::WHITE,
        });
        let output = renderer.render(&frame).expect("render succeeds");
        assert_eq!(output.pixel(0, 0).expect("inside").alpha, 255);
        assert_eq!(output.pixel(1, 1).expect("inside").alpha, 0);
    }

    #[test]
    fn rasterizes_rectangles_by_pixel_center_coverage() {
        let mut renderer = CpuRenderer::new(RenderSize::new(2, 1)).expect("valid target");
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(0.2, 0.0, 0.2, 1.0),
            color: Color::WHITE,
        });
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(0.2, 0.0, 0.4, 1.0),
            color: Color::WHITE,
        });
        let output = renderer.render(&frame).expect("render succeeds");
        assert_eq!(output.pixel(0, 0).expect("inside").alpha, 255);
        assert_eq!(output.pixel(1, 0).expect("inside").alpha, 0);
    }

    #[test]
    fn rectangle_edges_use_half_open_pixel_center_coverage() {
        let mut renderer = CpuRenderer::new(RenderSize::new(2, 1)).expect("valid target");
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(0.5, 0.0, 0.5, 1.0),
            color: Color::WHITE,
        });
        let output = renderer.render(&frame).expect("render succeeds");
        assert_eq!(output.pixel(0, 0).expect("inside").alpha, 255);
        assert_eq!(output.pixel(1, 0).expect("inside").alpha, 0);
    }

    #[test]
    fn alpha_composites_over_the_previous_pixel() {
        let mut renderer = CpuRenderer::new(RenderSize::new(1, 1)).expect("valid target");
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::Clear(Color::new(0.0, 0.0, 1.0, 1.0)));
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            color: Color::new(1.0, 0.0, 0.0, 0.5),
        });
        let pixel = renderer
            .render(&frame)
            .expect("render succeeds")
            .pixel(0, 0)
            .expect("inside");
        assert_eq!(pixel.red, 128);
        assert_eq!(pixel.blue, 127);
        assert_eq!(pixel.alpha, 255);
    }

    #[test]
    fn rejects_invalid_geometry() {
        let mut renderer = CpuRenderer::new(RenderSize::new(2, 2)).expect("valid target");
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(0.0, 0.0, f64::NAN, 1.0),
            color: Color::WHITE,
        });
        assert_eq!(
            renderer.render(&frame).err(),
            Some(RenderError::InvalidGeometry)
        );
    }

    #[test]
    fn rejects_finite_geometry_with_overflowing_edges() {
        let mut renderer = CpuRenderer::new(RenderSize::new(2, 2)).expect("valid target");
        for rect in [
            Rect::new(f64::MAX, 0.0, f64::MAX, 1.0),
            Rect::new(0.0, f64::MAX, 1.0, f64::MAX),
        ] {
            let mut frame = RenderFrame::new();
            frame.push(DrawCommand::FillRect {
                rect,
                color: Color::WHITE,
            });
            assert_eq!(
                renderer.render(&frame).err(),
                Some(RenderError::InvalidGeometry)
            );
        }
    }

    #[test]
    fn invalid_frame_does_not_partially_modify_the_output() {
        let mut renderer = CpuRenderer::new(RenderSize::new(1, 1)).expect("valid target");
        let mut initial = RenderFrame::new();
        initial.push(DrawCommand::Clear(Color::WHITE));
        renderer.render(&initial).expect("initial render");
        let before = renderer.output().clone();

        let mut invalid = RenderFrame::new();
        invalid.push(DrawCommand::Clear(Color::new(1.0, 0.0, 0.0, 1.0)));
        invalid.push(DrawCommand::FillRect {
            rect: Rect::new(0.0, 0.0, -1.0, 1.0),
            color: Color::BLACK,
        });

        assert_eq!(
            renderer.render(&invalid).err(),
            Some(RenderError::InvalidGeometry)
        );
        assert_eq!(renderer.output(), &before);
    }

    fn render_pixel(source: Color, destination: Color) -> super::Pixel {
        let mut renderer = CpuRenderer::new(RenderSize::new(1, 1)).expect("valid target");
        let mut frame = RenderFrame::new();
        frame.push(DrawCommand::Clear(destination));
        frame.push(DrawCommand::FillRect {
            rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            color: source,
        });
        renderer
            .render(&frame)
            .expect("render succeeds")
            .pixel(0, 0)
            .expect("inside")
    }

    #[test]
    fn transparent_source_over_transparent_destination_stays_transparent() {
        assert_eq!(
            render_pixel(
                Color::new(1.0, 0.5, 0.25, 0.0),
                Color::new(0.2, 0.4, 0.6, 0.0),
            ),
            super::Pixel::default()
        );
    }

    #[test]
    fn transparent_source_preserves_translucent_destination() {
        let destination = Color::new(0.0, 0.0, 1.0, 0.5);
        assert_eq!(
            render_pixel(Color::new(1.0, 0.0, 0.0, 0.0), destination),
            super::Pixel::from_color(destination)
        );
    }

    #[test]
    fn translucent_source_over_translucent_destination_has_exact_rgba() {
        assert_eq!(
            render_pixel(
                Color::new(1.0, 0.0, 0.0, 0.5),
                Color::new(0.0, 0.0, 1.0, 0.5),
            ),
            super::Pixel {
                red: 170,
                green: 0,
                blue: 85,
                alpha: 192,
            }
        );
    }

    #[test]
    fn opaque_source_replaces_translucent_destination_color() {
        assert_eq!(
            render_pixel(
                Color::new(0.25, 0.5, 0.75, 1.0),
                Color::new(1.0, 0.0, 0.0, 0.5),
            ),
            super::Pixel {
                red: 64,
                green: 128,
                blue: 191,
                alpha: 255,
            }
        );
    }

    #[test]
    fn timestamp_subtraction_is_checked() {
        let earlier = FrameTimestamp::from_nanos(10);
        let later = FrameTimestamp::from_nanos(30);
        assert_eq!(later.elapsed_since(earlier), Some(20));
        assert_eq!(earlier.elapsed_since(later), None);
    }
}

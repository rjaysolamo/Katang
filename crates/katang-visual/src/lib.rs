#![forbid(unsafe_code)]
//! Renderer-independent visual values and effect parameters for Katang.

use katang_interpolate::{lerp_f64, Interpolate, Point2};

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

fn unit(value: f64) -> f64 {
    finite_or_zero(value).clamp(0.0, 1.0)
}

fn non_negative(value: f64) -> f64 {
    finite_or_zero(value).max(0.0)
}

/// An RGBA color with normalized channels in the inclusive range 0..=1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Color {
    /// Red channel.
    pub red: f64,
    /// Green channel.
    pub green: f64,
    /// Blue channel.
    pub blue: f64,
    /// Alpha channel.
    pub alpha: f64,
}

impl Color {
    /// Creates a color and clamps every channel to 0..=1.
    #[must_use]
    pub fn new(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red: unit(red),
            green: unit(green),
            blue: unit(blue),
            alpha: unit(alpha),
        }
    }

    /// Returns an opaque black color.
    pub const BLACK: Self = Self {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
        alpha: 1.0,
    };

    /// Returns an opaque white color.
    pub const WHITE: Self = Self {
        red: 1.0,
        green: 1.0,
        blue: 1.0,
        alpha: 1.0,
    };
}

impl Interpolate for Color {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        Self::new(
            lerp_f64(from.red, to.red, progress),
            lerp_f64(from.green, to.green, progress),
            lerp_f64(from.blue, to.blue, progress),
            lerp_f64(from.alpha, to.alpha, progress),
        )
    }
}

/// A normalized opacity value.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Opacity(f64);

impl Opacity {
    /// Creates opacity clamped to 0..=1.
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self(unit(value))
    }

    /// Returns the normalized opacity.
    #[must_use]
    pub const fn value(self) -> f64 {
        self.0
    }
}

impl Interpolate for Opacity {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        Self::new(lerp_f64(from.0, to.0, progress))
    }
}

/// A non-negative blur radius in renderer-defined units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Blur {
    /// Blur radius.
    pub radius: f64,
}

impl Blur {
    /// Creates a blur parameter with a finite, non-negative radius.
    #[must_use]
    pub fn new(radius: f64) -> Self {
        Self {
            radius: non_negative(radius),
        }
    }
}

impl Interpolate for Blur {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        Self::new(lerp_f64(from.radius, to.radius, progress))
    }
}

/// A drop shadow represented independently of any renderer.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shadow {
    /// Shadow offset.
    pub offset: Point2,
    /// Shadow blur radius.
    pub blur_radius: f64,
    /// Shadow spread amount.
    pub spread: f64,
    /// Shadow color.
    pub color: Color,
}

impl Shadow {
    /// Creates a shadow with non-negative blur and spread values.
    #[must_use]
    pub fn new(offset: Point2, blur_radius: f64, spread: f64, color: Color) -> Self {
        Self {
            offset: Point2 {
                x: finite_or_zero(offset.x),
                y: finite_or_zero(offset.y),
            },
            blur_radius: non_negative(blur_radius),
            spread: non_negative(spread),
            color,
        }
    }
}

impl Interpolate for Shadow {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        Self::new(
            Point2::interpolate(from.offset, to.offset, progress),
            lerp_f64(from.blur_radius, to.blur_radius, progress),
            lerp_f64(from.spread, to.spread, progress),
            Color::interpolate(from.color, to.color, progress),
        )
    }
}

/// A glow effect represented by radius, intensity, and color.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Glow {
    /// Glow radius.
    pub radius: f64,
    /// Glow intensity.
    pub intensity: f64,
    /// Glow color.
    pub color: Color,
}

impl Glow {
    /// Creates a glow with non-negative radius and intensity.
    #[must_use]
    pub fn new(radius: f64, intensity: f64, color: Color) -> Self {
        Self {
            radius: non_negative(radius),
            intensity: non_negative(intensity),
            color,
        }
    }
}

impl Interpolate for Glow {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        Self::new(
            lerp_f64(from.radius, to.radius, progress),
            lerp_f64(from.intensity, to.intensity, progress),
            Color::interpolate(from.color, to.color, progress),
        )
    }
}

/// A color stop in a linear gradient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    /// Stop position in the inclusive range 0..=1.
    pub position: f64,
    /// Color at this stop.
    pub color: Color,
}

impl GradientStop {
    /// Creates a gradient stop with a normalized position.
    #[must_use]
    pub fn new(position: f64, color: Color) -> Self {
        Self {
            position: unit(position),
            color,
        }
    }
}

/// A renderer-independent linear gradient.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    /// Direction in degrees, normalized to 0..360.
    pub angle_degrees: f64,
    /// Ordered gradient stops.
    pub stops: Vec<GradientStop>,
}

/// Errors returned when a gradient definition is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientError {
    /// A gradient requires at least two stops.
    TooFewStops,
    /// Every stop position must be finite and within 0..=1.
    InvalidStopPosition,
    /// Stop positions must be strictly increasing.
    StopsNotOrdered,
}

impl LinearGradient {
    /// Creates a gradient with at least two strictly ordered stops.
    pub fn new(angle_degrees: f64, stops: Vec<GradientStop>) -> Result<Self, GradientError> {
        if stops.len() < 2 {
            return Err(GradientError::TooFewStops);
        }
        if stops
            .iter()
            .any(|stop| !stop.position.is_finite() || !(0.0..=1.0).contains(&stop.position))
        {
            return Err(GradientError::InvalidStopPosition);
        }
        if stops
            .windows(2)
            .any(|pair| pair[0].position >= pair[1].position)
        {
            return Err(GradientError::StopsNotOrdered);
        }
        let angle = finite_or_zero(angle_degrees).rem_euclid(360.0);
        Ok(Self {
            angle_degrees: angle,
            stops,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Blur, Color, Glow, GradientError, GradientStop, LinearGradient, Opacity, Shadow};
    use katang_interpolate::{Interpolate, Point2};

    #[test]
    fn color_channels_are_normalized() {
        assert_eq!(
            Color::new(-1.0, 0.5, 2.0, f64::NAN),
            Color::new(0.0, 0.5, 1.0, 0.0)
        );
    }

    #[test]
    fn interpolates_color_and_opacity() {
        let color = Color::interpolate(Color::BLACK, Color::WHITE, 0.5);
        assert_eq!(color, Color::new(0.5, 0.5, 0.5, 1.0));
        let opacity = Opacity::interpolate(Opacity::new(0.0), Opacity::new(1.0), 0.25);
        assert_eq!(opacity.value(), 0.25);
    }

    #[test]
    fn blur_and_glow_reject_negative_parameters() {
        assert_eq!(Blur::new(-4.0).radius, 0.0);
        assert_eq!(Glow::new(-1.0, -2.0, Color::WHITE).radius, 0.0);
        assert_eq!(Glow::new(4.0, -2.0, Color::WHITE).intensity, 0.0);
    }

    #[test]
    fn interpolates_shadow_as_one_typed_value() {
        let from = Shadow::new(Point2 { x: 0.0, y: 2.0 }, 4.0, 0.0, Color::BLACK);
        let to = Shadow::new(Point2 { x: 10.0, y: 12.0 }, 8.0, 4.0, Color::WHITE);
        let frame = Shadow::interpolate(from, to, 0.5);
        assert_eq!(frame.offset, Point2 { x: 5.0, y: 7.0 });
        assert_eq!(frame.blur_radius, 6.0);
        assert_eq!(frame.spread, 2.0);
        assert_eq!(frame.color, Color::new(0.5, 0.5, 0.5, 1.0));
    }

    #[test]
    fn rejects_directly_constructed_invalid_gradient_stop_positions() {
        for position in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.1, 1.1] {
            let stops = vec![
                GradientStop {
                    position: 0.0,
                    color: Color::BLACK,
                },
                GradientStop {
                    position,
                    color: Color::WHITE,
                },
            ];
            assert_eq!(
                LinearGradient::new(0.0, stops),
                Err(GradientError::InvalidStopPosition)
            );
        }
    }

    #[test]
    fn validates_gradient_stops_and_normalizes_angle() {
        assert_eq!(
            LinearGradient::new(0.0, vec![GradientStop::new(0.5, Color::WHITE)]),
            Err(GradientError::TooFewStops)
        );
        assert_eq!(
            LinearGradient::new(
                0.0,
                vec![
                    GradientStop::new(0.5, Color::WHITE),
                    GradientStop::new(0.5, Color::BLACK),
                ],
            ),
            Err(GradientError::StopsNotOrdered)
        );
        let angle = LinearGradient::new(
            450.0,
            vec![
                GradientStop::new(0.0, Color::BLACK),
                GradientStop::new(1.0, Color::WHITE),
            ],
        )
        .map(|gradient| gradient.angle_degrees);
        assert_eq!(angle, Ok(90.0));
    }
}

/// Deterministic, bounded particle simulation primitives.
pub mod particle;
pub use particle::{Particle, ParticleEmitterConfig, ParticleError, ParticleSystem};

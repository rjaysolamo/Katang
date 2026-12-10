#![forbid(unsafe_code)]
//! Typed, allocation-free interpolation primitives.
//!
//! The [`Interpolate`] trait separates value interpolation from animation
//! timing and rendering. Implementations in this crate clamp finite progress to
//! the unit interval and map non-finite progress to the starting value.
//!
//! ```
//! use katang_interpolate::{Interpolate, Point2};
//!
//! let midpoint = Point2::interpolate(
//!     Point2 { x: 0.0, y: 10.0 },
//!     Point2 { x: 20.0, y: 30.0 },
//!     0.5,
//! );
//! assert_eq!(midpoint, Point2 { x: 10.0, y: 20.0 });
//! ```

/// Interpolates between two values using normalized progress.
///
/// Implementations should clamp finite progress to the inclusive unit interval
/// and define a deterministic result for non-finite progress. This trait is
/// independent of browser, graphics, and mobile platform types.
pub trait Interpolate: Copy {
    /// Returns the value between from and to at normalized progress.
    fn interpolate(from: Self, to: Self, progress: f64) -> Self;
}

/// Interpolates between two f64 values using normalized progress.
///
/// Progress is clamped to the inclusive unit interval. Non-finite progress maps to zero.
#[must_use]
pub fn lerp_f64(from: f64, to: f64, progress: f64) -> f64 {
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    from + (to - from) * t
}

impl Interpolate for f64 {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        lerp_f64(from, to, progress)
    }
}

impl Interpolate for f32 {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        lerp_f64(f64::from(from), f64::from(to), progress) as Self
    }
}

/// A two-dimensional point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point2 {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

impl Point2 {
    /// Linearly interpolates between two points.
    #[must_use]
    pub fn lerp(self, to: Self, progress: f64) -> Self {
        Self {
            x: lerp_f64(self.x, to.x, progress),
            y: lerp_f64(self.y, to.y, progress),
        }
    }
}

impl Interpolate for Point2 {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        from.lerp(to, progress)
    }
}

#[cfg(test)]
mod tests {
    use super::{lerp_f64, Interpolate, Point2};

    #[test]
    fn interpolates_midpoint() {
        assert_eq!(lerp_f64(0.0, 10.0, 0.5), 5.0);
        assert_eq!(f32::interpolate(0.0, 10.0, 0.5), 5.0);
    }

    #[test]
    fn default_point_is_the_origin() {
        assert_eq!(Point2::default(), Point2 { x: 0.0, y: 0.0 });
    }

    #[test]
    fn interpolates_points() {
        let point =
            Point2::interpolate(Point2 { x: 0.0, y: 10.0 }, Point2 { x: 10.0, y: 20.0 }, 0.5);
        assert_eq!(point, Point2 { x: 5.0, y: 15.0 });
    }

    #[test]
    fn non_finite_progress_returns_start_value() {
        assert_eq!(f64::interpolate(2.0, 8.0, f64::NAN), 2.0);
    }
}

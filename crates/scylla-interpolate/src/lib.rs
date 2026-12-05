#![forbid(unsafe_code)]
//! Typed, allocation-free interpolation primitives.

/// Interpolates between two `f64` values using normalized progress.
///
/// Progress is clamped to `0.0..=1.0`. Non-finite progress maps to zero.
#[must_use]
pub fn lerp_f64(from: f64, to: f64, progress: f64) -> f64 {
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    from + (to - from) * t
}

/// A two-dimensional point.
#[derive(Debug, Clone, Copy, PartialEq)]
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

#[cfg(test)]
mod tests {
    use super::{lerp_f64, Point2};

    #[test]
    fn interpolates_midpoint() {
        assert_eq!(lerp_f64(0.0, 10.0, 0.5), 5.0);
    }

    #[test]
    fn interpolates_points() {
        let point = Point2 { x: 0.0, y: 10.0 }.lerp(Point2 { x: 10.0, y: 20.0 }, 0.5);
        assert_eq!(point, Point2 { x: 5.0, y: 15.0 });
    }
}

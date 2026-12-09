#![forbid(unsafe_code)]
//! Validated, renderer-independent 2D cubic Bezier path geometry.

use katang_interpolate::Point2;

/// Errors returned by path construction and sampling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    /// A control point or sample parameter is not finite.
    NonFiniteInput,
    /// Sample progress must be within the inclusive unit interval.
    ProgressOutOfRange,
    /// A calculated coordinate or derivative is not finite.
    NumericOverflow,
    /// A path must contain at least one segment.
    EmptyPath,
}

/// A cubic Bezier segment in logical 2D coordinates.
///
/// The segment uses the standard four-point form: start, first control,
/// second control, and end. Progress is the Bezier parameter, not normalized
/// arc length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    start: Point2,
    control1: Point2,
    control2: Point2,
    end: Point2,
}

impl CubicBezier {
    /// Creates a cubic Bezier segment after validating all points.
    pub fn new(
        start: Point2,
        control1: Point2,
        control2: Point2,
        end: Point2,
    ) -> Result<Self, PathError> {
        if !is_finite(start) || !is_finite(control1) || !is_finite(control2) || !is_finite(end) {
            return Err(PathError::NonFiniteInput);
        }
        Ok(Self {
            start,
            control1,
            control2,
            end,
        })
    }

    /// Returns the segment's start point.
    #[must_use]
    pub const fn start(self) -> Point2 {
        self.start
    }

    /// Returns the segment's end point.
    #[must_use]
    pub const fn end(self) -> Point2 {
        self.end
    }

    /// Evaluates the segment at a finite parameter in the inclusive unit interval.
    pub fn sample(self, progress: f64) -> Result<Point2, PathError> {
        validate_progress(progress)?;
        let a = lerp(self.start, self.control1, progress);
        let b = lerp(self.control1, self.control2, progress);
        let c = lerp(self.control2, self.end, progress);
        let d = lerp(a, b, progress);
        let e = lerp(b, c, progress);
        let point = lerp(d, e, progress);
        if is_finite(point) {
            Ok(point)
        } else {
            Err(PathError::NumericOverflow)
        }
    }

    /// Returns the first derivative at a finite parameter in the unit interval.
    ///
    /// The returned vector is not normalized. A zero vector indicates a
    /// stationary or degenerate point on the curve.
    pub fn derivative(self, progress: f64) -> Result<Point2, PathError> {
        validate_progress(progress)?;
        let inverse = 1.0 - progress;
        let a = scale(subtract(self.control1, self.start), 3.0 * inverse * inverse);
        let b = scale(
            subtract(self.control2, self.control1),
            6.0 * inverse * progress,
        );
        let c = scale(subtract(self.end, self.control2), 3.0 * progress * progress);
        let value = add(add(a, b), c);
        if is_finite(value) {
            Ok(value)
        } else {
            Err(PathError::NumericOverflow)
        }
    }

    /// Returns a normalized tangent, or None at a stationary point.
    pub fn unit_tangent(self, progress: f64) -> Result<Option<Point2>, PathError> {
        let derivative = self.derivative(progress)?;
        let length = derivative.x.hypot(derivative.y);
        if !length.is_finite() {
            return Err(PathError::NumericOverflow);
        }
        if length <= f64::EPSILON {
            return Ok(None);
        }
        Ok(Some(Point2 {
            x: derivative.x / length,
            y: derivative.y / length,
        }))
    }

    /// Returns the tangent heading in radians, or None at a stationary point.
    pub fn heading_radians(self, progress: f64) -> Result<Option<f64>, PathError> {
        Ok(self
            .unit_tangent(progress)?
            .map(|tangent| tangent.y.atan2(tangent.x)))
    }
}

/// A connected sequence of cubic Bezier segments.
#[derive(Debug, Clone, PartialEq)]
pub struct Path2 {
    segments: Vec<CubicBezier>,
}

impl Path2 {
    /// Returns the number of segments in the path.
    #[must_use]
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// Returns whether the path has no segments.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// Returns a segment by its zero-based index.
    #[must_use]
    pub fn segment(&self, index: usize) -> Option<&CubicBezier> {
        self.segments.get(index)
    }

    /// Returns the connected segments in insertion order.
    #[must_use]
    pub fn segments(&self) -> &[CubicBezier] {
        &self.segments
    }
}

/// Builds a connected cubic Bezier path.
#[derive(Debug, Clone)]
pub struct PathBuilder {
    current: Point2,
    segments: Vec<CubicBezier>,
}

impl PathBuilder {
    /// Starts a path at a finite point.
    pub fn new(start: Point2) -> Result<Self, PathError> {
        if !is_finite(start) {
            return Err(PathError::NonFiniteInput);
        }
        Ok(Self {
            current: start,
            segments: Vec::new(),
        })
    }

    /// Appends a cubic segment from the current endpoint to end.
    pub fn cubic_to(
        &mut self,
        control1: Point2,
        control2: Point2,
        end: Point2,
    ) -> Result<&mut Self, PathError> {
        let segment = CubicBezier::new(self.current, control1, control2, end)?;
        self.segments.push(segment);
        self.current = end;
        Ok(self)
    }

    /// Finishes the path, rejecting an empty path.
    pub fn build(self) -> Result<Path2, PathError> {
        if self.segments.is_empty() {
            return Err(PathError::EmptyPath);
        }
        Ok(Path2 {
            segments: self.segments,
        })
    }
}

fn validate_progress(progress: f64) -> Result<(), PathError> {
    if !progress.is_finite() {
        return Err(PathError::NonFiniteInput);
    }
    if !(0.0..=1.0).contains(&progress) {
        return Err(PathError::ProgressOutOfRange);
    }
    Ok(())
}

fn is_finite(point: Point2) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn lerp(from: Point2, to: Point2, progress: f64) -> Point2 {
    Point2 {
        x: from.x + (to.x - from.x) * progress,
        y: from.y + (to.y - from.y) * progress,
    }
}

fn subtract(from: Point2, to: Point2) -> Point2 {
    Point2 {
        x: from.x - to.x,
        y: from.y - to.y,
    }
}

fn add(left: Point2, right: Point2) -> Point2 {
    Point2 {
        x: left.x + right.x,
        y: left.y + right.y,
    }
}

fn scale(point: Point2, factor: f64) -> Point2 {
    Point2 {
        x: point.x * factor,
        y: point.y * factor,
    }
}

#[cfg(test)]
mod tests {
    use super::{CubicBezier, Path2, PathBuilder, PathError};
    use katang_interpolate::Point2;

    fn point(x: f64, y: f64) -> Point2 {
        Point2 { x, y }
    }

    fn curve() -> CubicBezier {
        CubicBezier::new(
            point(0.0, 0.0),
            point(0.0, 10.0),
            point(10.0, 10.0),
            point(10.0, 0.0),
        )
        .expect("finite curve")
    }

    #[test]
    fn samples_exact_endpoints_and_midpoint() {
        let curve = curve();
        assert_eq!(curve.sample(0.0), Ok(point(0.0, 0.0)));
        assert_eq!(curve.sample(1.0), Ok(point(10.0, 0.0)));
        assert_eq!(curve.sample(0.5), Ok(point(5.0, 7.5)));
    }

    #[test]
    fn rejects_non_finite_points_and_progress() {
        assert_eq!(
            CubicBezier::new(
                point(f64::NAN, 0.0),
                point(0.0, 0.0),
                point(1.0, 1.0),
                point(2.0, 0.0),
            ),
            Err(PathError::NonFiniteInput)
        );
        assert_eq!(
            curve().sample(f64::INFINITY),
            Err(PathError::NonFiniteInput)
        );
        assert_eq!(curve().sample(1.1), Err(PathError::ProgressOutOfRange));
    }

    #[test]
    fn calculates_unit_tangent_and_heading() {
        assert_eq!(curve().unit_tangent(0.0), Ok(Some(point(0.0, 1.0))));
        let heading = curve()
            .heading_radians(0.0)
            .expect("valid heading")
            .expect("moving curve");
        assert!((heading - std::f64::consts::FRAC_PI_2).abs() < 1.0e-12);
    }

    #[test]
    fn stationary_curve_has_no_unit_tangent() {
        let stationary = CubicBezier::new(
            point(1.0, 1.0),
            point(1.0, 1.0),
            point(1.0, 1.0),
            point(1.0, 1.0),
        )
        .expect("finite curve");
        assert_eq!(stationary.unit_tangent(0.5), Ok(None));
        assert_eq!(stationary.heading_radians(0.5), Ok(None));
    }

    #[test]
    fn builder_connects_segments_in_order() {
        let mut builder = PathBuilder::new(point(0.0, 0.0)).expect("finite start");
        builder
            .cubic_to(point(0.0, 1.0), point(1.0, 1.0), point(1.0, 0.0))
            .expect("first segment")
            .cubic_to(point(1.0, -1.0), point(2.0, -1.0), point(2.0, 0.0))
            .expect("second segment");
        let path: Path2 = builder.build().expect("non-empty path");
        assert_eq!(path.segment_count(), 2);
        assert_eq!(
            path.segment(0).map(|segment| segment.start()),
            Some(point(0.0, 0.0))
        );
        assert_eq!(
            path.segment(0).map(|segment| segment.end()),
            Some(point(1.0, 0.0))
        );
        assert_eq!(
            path.segment(1).map(|segment| segment.start()),
            Some(point(1.0, 0.0))
        );
        assert_eq!(
            path.segment(1).map(|segment| segment.end()),
            Some(point(2.0, 0.0))
        );
    }

    #[test]
    fn builder_rejects_empty_paths_and_non_finite_points() {
        assert_eq!(
            PathBuilder::new(point(0.0, 0.0))
                .expect("start")
                .build()
                .err(),
            Some(PathError::EmptyPath)
        );
        assert_eq!(
            PathBuilder::new(point(f64::NAN, 0.0)).err(),
            Some(PathError::NonFiniteInput)
        );
    }

    #[test]
    fn repeated_samples_are_deterministic() {
        let curve = curve();
        let first = curve.sample(0.375);
        let second = curve.sample(0.375);
        assert_eq!(first, second);
    }
}

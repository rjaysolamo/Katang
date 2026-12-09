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
    /// Arc-length tolerance must be finite and greater than zero.
    InvalidTolerance,
    /// The requested arc-length tolerance could not be met within the subdivision limit.
    ToleranceNotMet,
    /// Distance is negative or exceeds the estimated segment length.
    DistanceOutOfRange,
}

/// A conservative interval containing a cubic Bezier segment's arc length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcLengthEstimate {
    lower_bound: f64,
    upper_bound: f64,
}

impl ArcLengthEstimate {
    /// Returns the conservative lower bound, formed from subdivided chord lengths.
    #[must_use]
    pub const fn lower_bound(self) -> f64 {
        self.lower_bound
    }

    /// Returns the conservative upper bound, formed from control-polygon lengths.
    #[must_use]
    pub const fn upper_bound(self) -> f64 {
        self.upper_bound
    }

    /// Returns the midpoint of the interval as a deterministic length estimate.
    #[must_use]
    pub fn estimate(self) -> f64 {
        self.lower_bound + (self.upper_bound - self.lower_bound) * 0.5
    }

    /// Returns the width of the conservative interval.
    #[must_use]
    pub fn uncertainty(self) -> f64 {
        self.upper_bound - self.lower_bound
    }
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

    /// Samples the segment at an absolute distance from its start.
    ///
    /// Distance is measured in logical coordinate units. Total and partial
    /// lengths use the supplied absolute tolerance; inversion uses a fixed
    /// 40-step bisection for deterministic results. Distances outside the
    /// estimated segment length are rejected.
    pub fn sample_at_distance(self, distance: f64, tolerance: f64) -> Result<Point2, PathError> {
        if !distance.is_finite() {
            return Err(PathError::NonFiniteInput);
        }
        if distance < 0.0 {
            return Err(PathError::DistanceOutOfRange);
        }
        let total = self.arc_length(tolerance)?.estimate();
        if distance > total {
            return Err(PathError::DistanceOutOfRange);
        }
        if distance == 0.0 || total == 0.0 {
            return Ok(self.start);
        }
        if distance == total {
            return Ok(self.end);
        }
        let mut lower = 0.0;
        let mut upper = 1.0;
        for _ in 0..40 {
            let progress = lower + (upper - lower) * 0.5;
            let (prefix, _) = split_at(self, progress)?;
            let prefix_length = prefix.arc_length(tolerance)?.estimate();
            if prefix_length < distance {
                lower = progress;
            } else {
                upper = progress;
            }
        }
        self.sample(lower + (upper - lower) * 0.5)
    }

    /// Samples by normalized distance progress in the inclusive unit interval.
    ///
    /// Progress represents a fraction of estimated total arc length rather
    /// than the cubic Bezier parameter.
    pub fn sample_at_distance_progress(
        self,
        progress: f64,
        tolerance: f64,
    ) -> Result<Point2, PathError> {
        validate_progress(progress)?;
        let total = self.arc_length(tolerance)?.estimate();
        self.sample_at_distance(total * progress, tolerance)
    }

    /// Estimates arc length with a conservative interval no wider than tolerance.
    ///
    /// The algorithm recursively subdivides the curve using De Casteljau's
    /// construction. For each accepted subcurve, its endpoint chord is a lower
    /// bound and its control-polygon length is an upper bound. Subdivision
    /// continues until the sum of these interval widths is at most tolerance.
    ///
    /// Tolerance is an absolute distance in the same logical units as the
    /// control points. It must be finite and greater than zero. The algorithm
    /// has a fixed maximum subdivision depth and returns
    /// [`PathError::ToleranceNotMet`] rather than silently exceeding the requested
    /// bound.
    pub fn arc_length(self, tolerance: f64) -> Result<ArcLengthEstimate, PathError> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(PathError::InvalidTolerance);
        }
        let mut remaining_subdivisions = MAX_ARC_LENGTH_SUBDIVISIONS;
        arc_length_bounds(self, tolerance, 0, &mut remaining_subdivisions)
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

const MAX_ARC_LENGTH_SUBDIVISION_DEPTH: u8 = 20;
const MAX_ARC_LENGTH_SUBDIVISIONS: usize = 65_536;

fn arc_length_bounds(
    curve: CubicBezier,
    tolerance: f64,
    depth: u8,
    remaining_subdivisions: &mut usize,
) -> Result<ArcLengthEstimate, PathError> {
    if *remaining_subdivisions == 0 {
        return Err(PathError::ToleranceNotMet);
    }
    *remaining_subdivisions -= 1;
    let lower = distance(curve.start, curve.end)?;
    let first = distance(curve.start, curve.control1)?;
    let second = distance(curve.control1, curve.control2)?;
    let third = distance(curve.control2, curve.end)?;
    let upper = checked_sum(checked_sum(first, second)?, third)?.max(lower);
    let width = upper - lower;

    if width <= tolerance {
        return Ok(ArcLengthEstimate {
            lower_bound: lower,
            upper_bound: upper,
        });
    }
    if depth >= MAX_ARC_LENGTH_SUBDIVISION_DEPTH {
        return Err(PathError::ToleranceNotMet);
    }

    let (left, right) = split_half(curve)?;
    let half_tolerance = tolerance * 0.5;
    let left_bounds = arc_length_bounds(left, half_tolerance, depth + 1, remaining_subdivisions)?;
    let right_bounds = arc_length_bounds(right, half_tolerance, depth + 1, remaining_subdivisions)?;
    Ok(ArcLengthEstimate {
        lower_bound: checked_sum(left_bounds.lower_bound, right_bounds.lower_bound)?,
        upper_bound: checked_sum(left_bounds.upper_bound, right_bounds.upper_bound)?,
    })
}

fn split_at(curve: CubicBezier, progress: f64) -> Result<(CubicBezier, CubicBezier), PathError> {
    let p01 = lerp(curve.start, curve.control1, progress);
    let p12 = lerp(curve.control1, curve.control2, progress);
    let p23 = lerp(curve.control2, curve.end, progress);
    let p012 = lerp(p01, p12, progress);
    let p123 = lerp(p12, p23, progress);
    let center = lerp(p012, p123, progress);
    if !is_finite(p01)
        || !is_finite(p12)
        || !is_finite(p23)
        || !is_finite(p012)
        || !is_finite(p123)
        || !is_finite(center)
    {
        return Err(PathError::NumericOverflow);
    }
    Ok((
        CubicBezier {
            start: curve.start,
            control1: p01,
            control2: p012,
            end: center,
        },
        CubicBezier {
            start: center,
            control1: p123,
            control2: p23,
            end: curve.end,
        },
    ))
}

fn split_half(curve: CubicBezier) -> Result<(CubicBezier, CubicBezier), PathError> {
    let p01 = midpoint(curve.start, curve.control1);
    let p12 = midpoint(curve.control1, curve.control2);
    let p23 = midpoint(curve.control2, curve.end);
    let p012 = midpoint(p01, p12);
    let p123 = midpoint(p12, p23);
    let center = midpoint(p012, p123);
    if !is_finite(p01)
        || !is_finite(p12)
        || !is_finite(p23)
        || !is_finite(p012)
        || !is_finite(p123)
        || !is_finite(center)
    {
        return Err(PathError::NumericOverflow);
    }
    Ok((
        CubicBezier {
            start: curve.start,
            control1: p01,
            control2: p012,
            end: center,
        },
        CubicBezier {
            start: center,
            control1: p123,
            control2: p23,
            end: curve.end,
        },
    ))
}

fn midpoint(left: Point2, right: Point2) -> Point2 {
    Point2 {
        x: left.x * 0.5 + right.x * 0.5,
        y: left.y * 0.5 + right.y * 0.5,
    }
}

fn distance(left: Point2, right: Point2) -> Result<f64, PathError> {
    let length = (right.x - left.x).hypot(right.y - left.y);
    if length.is_finite() {
        Ok(length)
    } else {
        Err(PathError::NumericOverflow)
    }
}

fn checked_sum(left: f64, right: f64) -> Result<f64, PathError> {
    let sum = left + right;
    if sum.is_finite() {
        Ok(sum)
    } else {
        Err(PathError::NumericOverflow)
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
    use super::{ArcLengthEstimate, CubicBezier, Path2, PathBuilder, PathError};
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
    fn straight_line_has_exact_arc_length_bounds() {
        let line = CubicBezier::new(
            point(0.0, 0.0),
            point(3.0, 0.0),
            point(7.0, 0.0),
            point(10.0, 0.0),
        )
        .expect("finite line");
        let estimate: ArcLengthEstimate = line.arc_length(0.001).expect("line length");
        assert_eq!(estimate.lower_bound(), 10.0);
        assert_eq!(estimate.upper_bound(), 10.0);
        assert_eq!(estimate.estimate(), 10.0);
        assert_eq!(estimate.uncertainty(), 0.0);
    }

    #[test]
    fn curved_arc_length_respects_requested_interval_width() {
        let tolerance = 0.01;
        let estimate = curve().arc_length(tolerance).expect("bounded arc length");
        assert!(estimate.lower_bound() <= estimate.estimate());
        assert!(estimate.estimate() <= estimate.upper_bound());
        assert!(estimate.uncertainty() <= tolerance);
        assert!(estimate.estimate() > 10.0);
    }

    #[test]
    fn degenerate_curve_has_zero_arc_length() {
        let stationary = CubicBezier::new(
            point(2.0, 3.0),
            point(2.0, 3.0),
            point(2.0, 3.0),
            point(2.0, 3.0),
        )
        .expect("finite curve");
        let estimate = stationary.arc_length(0.0001).expect("zero length");
        assert_eq!(estimate.lower_bound(), 0.0);
        assert_eq!(estimate.upper_bound(), 0.0);
    }

    #[test]
    fn arc_length_rejects_invalid_tolerance() {
        assert_eq!(curve().arc_length(0.0), Err(PathError::InvalidTolerance));
        assert_eq!(
            curve().arc_length(f64::NAN),
            Err(PathError::InvalidTolerance)
        );
    }

    #[test]
    fn arc_length_rejects_unachievable_tolerance_with_bounded_work() {
        assert_eq!(
            curve().arc_length(f64::MIN_POSITIVE),
            Err(PathError::ToleranceNotMet)
        );
    }

    #[test]
    fn arc_length_rejects_numeric_overflow() {
        let huge = f64::MAX;
        let curve = CubicBezier::new(
            point(-huge, 0.0),
            point(-huge, 1.0),
            point(huge, 1.0),
            point(huge, 0.0),
        )
        .expect("finite coordinates");
        assert_eq!(curve.arc_length(0.1), Err(PathError::NumericOverflow));
    }

    #[test]
    fn samples_straight_curve_by_absolute_distance() {
        let line = CubicBezier::new(
            point(0.0, 0.0),
            point(3.0, 0.0),
            point(7.0, 0.0),
            point(10.0, 0.0),
        )
        .expect("finite line");
        let sampled = line
            .sample_at_distance(2.5, 0.001)
            .expect("valid distance");
        assert!((sampled.x - 2.5).abs() < 1.0e-9);
        assert_eq!(sampled.y, 0.0);
    }

    #[test]
    fn samples_by_normalized_arc_length_progress() {
        let line = CubicBezier::new(
            point(0.0, 0.0),
            point(3.0, 0.0),
            point(7.0, 0.0),
            point(10.0, 0.0),
        )
        .expect("finite line");
        let sampled = line
            .sample_at_distance_progress(0.5, 0.001)
            .expect("valid distance progress");
        assert!((sampled.x - 5.0).abs() < 1.0e-9);
        assert_eq!(sampled.y, 0.0);
    }

    #[test]
    fn distance_sampling_rejects_invalid_distances_and_progress() {
        assert_eq!(
            curve().sample_at_distance(f64::NAN, 0.01),
            Err(PathError::NonFiniteInput)
        );
        assert_eq!(
            curve().sample_at_distance(-1.0, 0.01),
            Err(PathError::DistanceOutOfRange)
        );
        assert_eq!(
            curve().sample_at_distance(100.0, 0.01),
            Err(PathError::DistanceOutOfRange)
        );
        assert_eq!(
            curve().sample_at_distance_progress(1.1, 0.01),
            Err(PathError::ProgressOutOfRange)
        );
    }

    #[test]
    fn zero_length_curve_returns_its_only_point_for_zero_progress() {
        let stationary = CubicBezier::new(
            point(4.0, 5.0),
            point(4.0, 5.0),
            point(4.0, 5.0),
            point(4.0, 5.0),
        )
        .expect("finite curve");
        assert_eq!(
            stationary.sample_at_distance_progress(0.5, 0.001),
            Ok(point(4.0, 5.0))
        );
        assert_eq!(
            stationary.sample_at_distance(0.0, 0.001),
            Ok(point(4.0, 5.0))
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

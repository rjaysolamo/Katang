#![forbid(unsafe_code)]
//! Validated, renderer-independent 2D cubic Bezier path geometry.

//! Validated, renderer-independent 2D cubic Bezier path geometry.
//!
//! A cubic segment uses four logical-coordinate points: start, two control
//! points, and end. Its `sample` parameter is the Bezier parameter, not
//! distance along the curve. Use `sample_at_distance` or
//! `sample_at_distance_progress` when motion should advance by estimated
//! arc length instead.
//!
//! Arc-length operations require a finite, positive absolute tolerance in the
//! same coordinate units as the points. The implementation returns an error
//! when its bounded subdivision cannot satisfy that tolerance; it does not
//! silently return a lower-accuracy estimate. `PathMotion` estimates segment
//! lengths at construction and uses the caller's monotonic millisecond clock
//! when sampled.
//!
//! # Example
//!
//! ```
//! use katang_interpolate::Point2;
//! use katang_path::PathBuilder;
//!
//! let mut builder = PathBuilder::new(Point2 { x: 0.0, y: 0.0 })?;
//! builder.cubic_to(
//!     Point2 { x: 0.0, y: 10.0 },
//!     Point2 { x: 10.0, y: 10.0 },
//!     Point2 { x: 10.0, y: 0.0 },
//! )?;
//! let path = builder.build()?;
//! let segment = path.segment(0).ok_or("missing segment")?;
//! let midpoint = segment.sample(0.5)?;
//! assert!(midpoint.x.is_finite() && midpoint.y.is_finite());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
use katang_core::{Animation, AnimationConfig, AnimationState};
use katang_easing::Ease;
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

/// A sampled frame from time-based path motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathMotionFrame {
    /// Position along the path.
    pub position: Point2,
    /// Raw time progress before easing, in the inclusive unit interval.
    pub raw_progress: f64,
    /// Eased distance progress, clamped to the path's inclusive unit interval.
    pub progress: f64,
    /// Whether the underlying animation completed.
    pub completed: bool,
}

/// Drives a connected path using KATANG's existing animation clock and easing.
///
/// The host supplies monotonic timestamps through the tick method. The motion
/// owns no clock or platform resources. Segment arc lengths are estimated once
/// during construction; each frame samples the selected segment using the
/// configured distance tolerance.
#[derive(Debug, Clone)]
pub struct PathMotion {
    path: Path2,
    animation: Animation,
    ease: Ease,
    tolerance: f64,
    segment_lengths: Vec<f64>,
    total_length: f64,
}

impl PathMotion {
    /// Creates path motion after validating its arc-length tolerance and path.
    pub fn new(
        path: Path2,
        config: AnimationConfig,
        ease: Ease,
        tolerance: f64,
    ) -> Result<Self, PathError> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(PathError::InvalidTolerance);
        }
        if path.is_empty() {
            return Err(PathError::EmptyPath);
        }

        let mut segment_lengths = Vec::with_capacity(path.segment_count());
        let mut total_length = 0.0;
        for segment in path.segments() {
            let length = segment.arc_length(tolerance)?.estimate();
            total_length = checked_sum(total_length, length)?;
            segment_lengths.push(length);
        }

        Ok(Self {
            path,
            animation: Animation::new(config),
            ease,
            tolerance,
            segment_lengths,
            total_length,
        })
    }

    /// Returns the current animation lifecycle state.
    #[must_use]
    pub fn state(&self) -> AnimationState {
        self.animation.state()
    }

    /// Starts or schedules motion at a caller-provided monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) {
        self.animation.play(now_ms);
    }

    /// Pauses motion while preserving its progress.
    pub fn pause(&mut self, now_ms: f64) {
        self.animation.pause(now_ms);
    }

    /// Resumes paused motion.
    pub fn resume(&mut self, now_ms: f64) {
        self.animation.resume(now_ms);
    }

    /// Cancels motion.
    pub fn cancel(&mut self) {
        self.animation.cancel();
    }

    /// Resets motion to its initial idle state.
    pub fn reset(&mut self) {
        self.animation.reset();
    }

    /// Advances motion and returns a sampled path frame when one is available.
    ///
    /// Easing curves that overshoot are clamped to the path endpoints. Arc
    /// length is cached at construction; the configured tolerance is reused
    /// when inverting the selected segment's distance on each frame.
    pub fn tick(&mut self, now_ms: f64) -> Option<Result<PathMotionFrame, PathError>> {
        let frame = self.animation.tick(now_ms)?;
        let progress = self.ease.sample(frame.progress).clamp(0.0, 1.0);
        let distance = self.total_length * progress;
        let position = match self.sample_distance(distance) {
            Ok(position) => position,
            Err(error) => return Some(Err(error)),
        };
        Some(Ok(PathMotionFrame {
            position,
            raw_progress: frame.progress,
            progress,
            completed: frame.completed,
        }))
    }

    fn sample_distance(&self, distance: f64) -> Result<Point2, PathError> {
        let first = self.path.segments().first().ok_or(PathError::EmptyPath)?;
        if self.total_length == 0.0 || distance <= 0.0 {
            return Ok(first.start());
        }
        if distance >= self.total_length {
            return self
                .path
                .segments()
                .last()
                .map(|segment| segment.end())
                .ok_or(PathError::EmptyPath);
        }

        let mut remaining = distance;
        for (segment, length) in self.path.segments().iter().zip(&self.segment_lengths) {
            if *length == 0.0 {
                continue;
            }
            if remaining <= *length {
                return segment.sample_at_distance(remaining, self.tolerance);
            }
            remaining -= *length;
        }

        self.path
            .segments()
            .last()
            .map(|segment| segment.end())
            .ok_or(PathError::EmptyPath)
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
        let sampled = line.sample_at_distance(2.5, 0.001).expect("valid distance");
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

    fn straight_path() -> Path2 {
        let mut builder = PathBuilder::new(point(0.0, 0.0)).expect("finite start");
        builder
            .cubic_to(point(3.0, 0.0), point(7.0, 0.0), point(10.0, 0.0))
            .expect("first segment")
            .cubic_to(point(13.0, 0.0), point(17.0, 0.0), point(20.0, 0.0))
            .expect("second segment");
        builder.build().expect("non-empty path")
    }

    #[test]
    fn time_based_path_motion_samples_across_connected_segments() {
        use super::PathMotion;
        use katang_core::{AnimationConfig, AnimationState};
        use katang_easing::Ease;

        let mut motion = PathMotion::new(
            straight_path(),
            AnimationConfig::new(1000.0),
            Ease::Linear,
            0.001,
        )
        .expect("valid path motion");
        motion.play(0.0);
        let frame = motion
            .tick(500.0)
            .expect("active frame")
            .expect("valid path sample");
        assert!((frame.position.x - 10.0).abs() < 1.0e-8);
        assert_eq!(frame.position.y, 0.0);
        assert_eq!(frame.raw_progress, 0.5);
        assert_eq!(frame.progress, 0.5);
        assert!(!frame.completed);

        let final_frame = motion
            .tick(1000.0)
            .expect("completion frame")
            .expect("valid endpoint");
        assert_eq!(final_frame.position, point(20.0, 0.0));
        assert!(final_frame.completed);
        assert_eq!(motion.state(), AnimationState::Completed);
    }

    #[test]
    fn time_based_path_motion_uses_existing_easing() {
        use super::PathMotion;
        use katang_core::AnimationConfig;
        use katang_easing::Ease;

        let mut motion = PathMotion::new(
            straight_path(),
            AnimationConfig::new(1000.0),
            Ease::InQuad,
            0.001,
        )
        .expect("valid path motion");
        motion.play(0.0);
        let frame = motion
            .tick(500.0)
            .expect("active frame")
            .expect("valid path sample");
        assert_eq!(frame.raw_progress, 0.5);
        assert_eq!(frame.progress, 0.25);
        assert!((frame.position.x - 5.0).abs() < 1.0e-8);
    }

    #[test]
    fn path_motion_reuses_core_delay_pause_and_resume_semantics() {
        use super::PathMotion;
        use katang_core::{AnimationConfig, AnimationState};
        use katang_easing::Ease;

        let config = AnimationConfig::new(100.0).with_delay(20.0);
        let mut motion = PathMotion::new(straight_path(), config, Ease::Linear, 0.001)
            .expect("valid path motion");
        motion.play(0.0);
        assert!(motion.tick(10.0).is_none());
        let first = motion
            .tick(45.0)
            .expect("active frame")
            .expect("valid sample");
        assert!((first.position.x - 5.0).abs() < 1.0e-8);

        motion.pause(50.0);
        assert_eq!(motion.state(), AnimationState::Paused);
        motion.resume(100.0);
        let resumed = motion
            .tick(120.0)
            .expect("resumed frame")
            .expect("valid sample");
        assert!((resumed.position.x - 10.0).abs() < 1.0e-8);
    }

    #[test]
    fn path_motion_clamps_easing_overshoot_to_path_endpoints() {
        use super::PathMotion;
        use katang_core::AnimationConfig;
        use katang_easing::Ease;

        let mut motion = PathMotion::new(
            straight_path(),
            AnimationConfig::new(100.0),
            Ease::OutBack,
            0.001,
        )
        .expect("valid path motion");
        motion.play(0.0);
        let frame = motion
            .tick(70.0)
            .expect("active frame")
            .expect("valid path sample");
        assert_eq!(frame.progress, 1.0);
        assert_eq!(frame.position, point(20.0, 0.0));
    }

    #[test]
    fn path_motion_handles_zero_length_paths_and_rejects_invalid_tolerance() {
        use super::PathMotion;
        use katang_core::AnimationConfig;
        use katang_easing::Ease;

        let mut builder = PathBuilder::new(point(4.0, 5.0)).expect("finite start");
        builder
            .cubic_to(point(4.0, 5.0), point(4.0, 5.0), point(4.0, 5.0))
            .expect("stationary segment");
        let path = builder.build().expect("non-empty path");
        assert_eq!(
            PathMotion::new(path.clone(), AnimationConfig::new(100.0), Ease::Linear, 0.0).err(),
            Some(PathError::InvalidTolerance)
        );

        let mut motion = PathMotion::new(path, AnimationConfig::new(100.0), Ease::Linear, 0.001)
            .expect("valid stationary path");
        motion.play(0.0);
        let frame = motion
            .tick(50.0)
            .expect("active frame")
            .expect("valid stationary sample");
        assert_eq!(frame.position, point(4.0, 5.0));
    }

    #[test]
    fn repeated_samples_are_deterministic() {
        let curve = curve();
        let first = curve.sample(0.375);
        let second = curve.sample(0.375);
        assert_eq!(first, second);
    }
}

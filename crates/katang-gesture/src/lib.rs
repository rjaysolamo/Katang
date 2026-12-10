#![forbid(unsafe_code)]
//! Platform-neutral, deterministic pointer and drag primitives.
//!
//! Hosts translate native pointer or touch events into [PointerSample] values
//! and supply monotonic timestamps. Coordinates use the host's consistent
//! logical-pixel space; this crate does not listen for events or own a clock.
//!
//! # Choosing a gesture tracker
//!
//! - [DragGesture] reports each movement sample's incremental [DragUpdate::delta]
//!   and displacement from the original point in [DragUpdate::total_delta].
//! - [SwipeGesture] recognizes a single-pointer swipe when the host calls
//!   [SwipeGesture::finish]. Both the minimum distance and maximum duration
//!   must pass; a failed recognition returns Ok(None).
//! - [TwoPointerGesture] tracks the same two pointer identifiers and reports
//!   centroid translation, distance-based scale, and signed rotation. A third
//!   pointer is not tracked by this type.
//!
//! # Host event and time responsibilities
//!
//! Convert platform coordinates into one consistent logical-pixel space and
//! pass the platform's monotonic event time in milliseconds to every sample.
//! Samples for an active single-pointer drag or swipe must use its original
//! pointer identifier and must not move backward in time. Two-pointer updates
//! may come from either tracked identifier and must not precede the latest
//! accepted timestamp for the pair. Equal timestamps are valid.
//!
//! Call finish when a gesture completes normally. Call cancel when the
//! platform reports cancellation, capture loss, or another interruption; a
//! cancelled gesture does not produce a final drag or swipe result. The host
//! remains responsible for event listeners, pointer capture, coordinate
//! conversion, frame scheduling, and deciding how gesture output affects UI.
//!
//! # Example: drag updates and swipe recognition
//!
//! This example uses logical pixels and host-supplied monotonic milliseconds.
//!
//! ~~~
//! use katang_gesture::{DragGesture, PointerSample, SwipeConfig, SwipeGesture};
//!
//! # fn main() -> Result<(), katang_gesture::GestureError> {
//! let mut drag = DragGesture::new();
//! drag.begin(PointerSample::new(7, 10.0, 20.0, 100.0)?)?;
//! let moved = drag.update(PointerSample::new(7, 18.0, 25.0, 116.0)?)?;
//! assert_eq!(moved.delta.x(), 8.0);
//! assert_eq!(moved.total_delta.y(), 5.0);
//! let ended = drag.finish(PointerSample::new(7, 20.0, 28.0, 132.0)?)?;
//! assert_eq!(ended.total_delta.x(), 10.0);
//!
//! let config = SwipeConfig::new(20.0, 300.0)?;
//! let mut swipe = SwipeGesture::new(config);
//! swipe.begin(PointerSample::new(9, 0.0, 0.0, 200.0)?)?;
//! let recognized = swipe.finish(PointerSample::new(9, 30.0, 0.0, 320.0)?)?;
//! assert!(recognized.is_some());
//! # Ok(())
//! # }
//! ~~~
//!
//! # Two-pointer gesture output
//!
//! Start [TwoPointerGesture] with two distinct [PointerSample] values.
//! Each subsequent [TwoPointerGesture::update] replaces the position for
//! exactly one tracked pointer and returns the current [TwoPointerUpdate].
//! scale is the current pointer distance divided by the initial distance;
//! rotation_radians is the signed change in the pointer-pair axis, normalized
//! to [-pi, pi]. The initial pointers must not occupy the same position.
//! Releasing either tracked pointer ends the pair with [TwoPointerGesture::finish].
//!
//! # Validation and errors
//!
//! Constructors reject non-finite coordinates and invalid timestamps or swipe
//! thresholds. Gesture operations return [GestureError] for inactive state,
//! duplicate activation, pointer mismatch, invalid pointer pairs, and
//! non-monotonic samples. A rejected sample does not advance the tracker's
//! stored sample; the host can submit a valid sample or cancel the gesture.

/// A point in the host-provided two-dimensional coordinate space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2 {
    x: f64,
    y: f64,
}

impl Point2 {
    /// Creates a point with finite coordinates.
    pub fn new(x: f64, y: f64) -> Result<Self, GestureError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(GestureError::InvalidCoordinate);
        }
        Ok(Self { x, y })
    }

    /// Returns the horizontal coordinate.
    #[must_use]
    pub const fn x(self) -> f64 {
        self.x
    }

    /// Returns the vertical coordinate.
    #[must_use]
    pub const fn y(self) -> f64 {
        self.y
    }

    /// Returns the vector from this point to another point.
    #[must_use]
    pub fn delta_to(self, other: Self) -> Self {
        Self {
            x: other.x - self.x,
            y: other.y - self.y,
        }
    }
}

/// One host-translated pointer or touch sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerSample {
    pointer_id: u64,
    position: Point2,
    timestamp_ms: f64,
}

impl PointerSample {
    /// Creates a sample with finite coordinates and timestamp.
    pub fn new(pointer_id: u64, x: f64, y: f64, timestamp_ms: f64) -> Result<Self, GestureError> {
        if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
            return Err(GestureError::InvalidTimestamp);
        }
        Ok(Self {
            pointer_id,
            position: Point2::new(x, y)?,
            timestamp_ms,
        })
    }

    /// Returns the host pointer identifier.
    #[must_use]
    pub const fn pointer_id(self) -> u64 {
        self.pointer_id
    }

    /// Returns the sampled position.
    #[must_use]
    pub const fn position(self) -> Point2 {
        self.position
    }

    /// Returns the host-supplied monotonic timestamp in milliseconds.
    #[must_use]
    pub const fn timestamp_ms(self) -> f64 {
        self.timestamp_ms
    }
}

/// Errors returned when pointer samples or drag transitions are invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureError {
    /// Coordinates must be finite.
    InvalidCoordinate,
    /// Timestamps must be finite and non-negative.
    InvalidTimestamp,
    /// A drag is already active.
    AlreadyActive,
    /// No drag is active.
    NotActive,
    /// A sample belongs to a different pointer.
    PointerMismatch,
    /// A sample timestamp precedes the previous sample.
    NonMonotonicTimestamp,
    /// Swipe distance and duration thresholds must be finite and positive.
    InvalidSwipeConfig,
    /// A two-pointer gesture requires two distinct pointer identifiers.
    InvalidPointerPair,
}

impl std::fmt::Display for GestureError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCoordinate => formatter.write_str("pointer coordinates must be finite"),
            Self::InvalidTimestamp => {
                formatter.write_str("pointer timestamp must be finite and non-negative")
            }
            Self::AlreadyActive => formatter.write_str("a drag is already active"),
            Self::NotActive => formatter.write_str("no drag is active"),
            Self::PointerMismatch => formatter.write_str("pointer does not own the active drag"),
            Self::NonMonotonicTimestamp => {
                formatter.write_str("pointer timestamps must be monotonic")
            }
            Self::InvalidSwipeConfig => {
                formatter.write_str("swipe thresholds must be finite and positive")
            }
            Self::InvalidPointerPair => {
                formatter.write_str("two-pointer gestures require distinct pointers")
            }
        }
    }
}

impl std::error::Error for GestureError {}

/// The current deterministic output of an active drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragUpdate {
    /// Pointer position when the drag began.
    pub origin: Point2,
    /// Most recently accepted pointer position.
    pub position: Point2,
    /// Movement since the previous accepted sample.
    pub delta: Point2,
    /// Total movement since the drag began.
    pub total_delta: Point2,
    /// Elapsed host time since the drag began, in milliseconds.
    pub elapsed_ms: f64,
}

/// The final output when an active drag ends normally.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragEnd {
    /// Pointer position when the drag began.
    pub origin: Point2,
    /// Final pointer position.
    pub position: Point2,
    /// Total movement since the drag began.
    pub total_delta: Point2,
    /// Elapsed host time since the drag began, in milliseconds.
    pub elapsed_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ActiveDrag {
    pointer_id: u64,
    origin: PointerSample,
    last: PointerSample,
}

/// Tracks one pointer's drag without owning platform event listeners or time.
///
/// A second pointer cannot take over an active drag. Call cancel when the host
/// reports pointer cancellation or loss; cancellation clears the active state.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct DragGesture {
    active: Option<ActiveDrag>,
}

impl DragGesture {
    /// Creates an idle drag tracker.
    #[must_use]
    pub const fn new() -> Self {
        Self { active: None }
    }

    /// Returns whether a drag is currently active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Begins tracking the sample's pointer.
    pub fn begin(&mut self, sample: PointerSample) -> Result<(), GestureError> {
        if self.active.is_some() {
            return Err(GestureError::AlreadyActive);
        }
        self.active = Some(ActiveDrag {
            pointer_id: sample.pointer_id,
            origin: sample,
            last: sample,
        });
        Ok(())
    }

    /// Accepts a movement sample and returns the updated drag output.
    pub fn update(&mut self, sample: PointerSample) -> Result<DragUpdate, GestureError> {
        let active = self.active.ok_or(GestureError::NotActive)?;
        validate_next(active, sample)?;
        let update = DragUpdate {
            origin: active.origin.position,
            position: sample.position,
            delta: active.last.position.delta_to(sample.position),
            total_delta: active.origin.position.delta_to(sample.position),
            elapsed_ms: sample.timestamp_ms - active.origin.timestamp_ms,
        };
        self.active = Some(ActiveDrag {
            last: sample,
            ..active
        });
        Ok(update)
    }

    /// Ends the drag with a final pointer sample.
    pub fn finish(&mut self, sample: PointerSample) -> Result<DragEnd, GestureError> {
        let active = self.active.ok_or(GestureError::NotActive)?;
        validate_next(active, sample)?;
        self.active = None;
        Ok(DragEnd {
            origin: active.origin.position,
            position: sample.position,
            total_delta: active.origin.position.delta_to(sample.position),
            elapsed_ms: sample.timestamp_ms - active.origin.timestamp_ms,
        })
    }

    /// Cancels an active drag, returning whether one was cleared.
    pub fn cancel(&mut self) -> bool {
        self.active.take().is_some()
    }
}

fn validate_next(active: ActiveDrag, sample: PointerSample) -> Result<(), GestureError> {
    if sample.pointer_id != active.pointer_id {
        return Err(GestureError::PointerMismatch);
    }
    if sample.timestamp_ms < active.last.timestamp_ms {
        return Err(GestureError::NonMonotonicTimestamp);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{DragGesture, GestureError, PointerSample};

    fn sample(pointer_id: u64, x: f64, y: f64, time: f64) -> PointerSample {
        PointerSample::new(pointer_id, x, y, time).expect("valid test sample")
    }

    #[test]
    fn drag_reports_incremental_and_total_movement() {
        let mut drag = DragGesture::new();
        drag.begin(sample(7, 10.0, 20.0, 100.0))
            .expect("begin drag");
        let first = drag.update(sample(7, 14.0, 25.0, 116.0)).expect("move");
        assert_eq!(first.delta.x(), 4.0);
        assert_eq!(first.delta.y(), 5.0);
        assert_eq!(first.total_delta.x(), 4.0);
        assert_eq!(first.elapsed_ms, 16.0);
        let second = drag.update(sample(7, 18.0, 22.0, 132.0)).expect("move");
        assert_eq!(second.delta.x(), 4.0);
        assert_eq!(second.delta.y(), -3.0);
        assert_eq!(second.total_delta.x(), 8.0);
        assert_eq!(second.total_delta.y(), 2.0);
    }

    #[test]
    fn finish_returns_final_displacement_and_resets_state() {
        let mut drag = DragGesture::new();
        drag.begin(sample(1, 0.0, 0.0, 5.0)).expect("begin drag");
        let ended = drag
            .finish(sample(1, 30.0, -5.0, 25.0))
            .expect("finish drag");
        assert_eq!(ended.total_delta.x(), 30.0);
        assert_eq!(ended.total_delta.y(), -5.0);
        assert_eq!(ended.elapsed_ms, 20.0);
        assert!(!drag.is_active());
    }

    #[test]
    fn cancellation_clears_state_and_allows_a_new_pointer() {
        let mut drag = DragGesture::new();
        drag.begin(sample(1, 0.0, 0.0, 0.0)).expect("begin drag");
        assert!(drag.cancel());
        assert!(!drag.cancel());
        drag.begin(sample(2, 1.0, 1.0, 1.0))
            .expect("begin new drag");
        assert!(drag.is_active());
    }

    #[test]
    fn rejects_pointer_mismatch_and_non_monotonic_time_without_mutation() {
        let mut drag = DragGesture::new();
        drag.begin(sample(1, 0.0, 0.0, 10.0)).expect("begin drag");
        assert_eq!(
            drag.update(sample(2, 1.0, 1.0, 11.0)),
            Err(GestureError::PointerMismatch)
        );
        assert_eq!(
            drag.update(sample(1, 1.0, 1.0, 9.0)),
            Err(GestureError::NonMonotonicTimestamp)
        );
        let update = drag.update(sample(1, 2.0, 3.0, 12.0)).expect("valid move");
        assert_eq!(update.total_delta.x(), 2.0);
    }

    #[test]
    fn rejects_invalid_samples_and_invalid_transitions() {
        assert_eq!(
            PointerSample::new(1, f64::NAN, 0.0, 0.0),
            Err(GestureError::InvalidCoordinate)
        );
        assert_eq!(
            PointerSample::new(1, 0.0, 0.0, f64::INFINITY),
            Err(GestureError::InvalidTimestamp)
        );
        let mut drag = DragGesture::new();
        assert_eq!(
            drag.update(sample(1, 0.0, 0.0, 0.0)),
            Err(GestureError::NotActive)
        );
        drag.begin(sample(1, 0.0, 0.0, 0.0)).expect("begin drag");
        assert_eq!(
            drag.begin(sample(2, 0.0, 0.0, 1.0)),
            Err(GestureError::AlreadyActive)
        );
    }
}

/// Cardinal direction of a recognized swipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeDirection {
    /// Movement primarily toward decreasing horizontal coordinates.
    Left,
    /// Movement primarily toward increasing horizontal coordinates.
    Right,
    /// Movement primarily toward decreasing vertical coordinates.
    Up,
    /// Movement primarily toward increasing vertical coordinates.
    Down,
}

/// Thresholds used to recognize a swipe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwipeConfig {
    min_distance_px: f64,
    max_duration_ms: f64,
}

impl SwipeConfig {
    /// Creates thresholds with a minimum travel distance and maximum duration.
    ///
    /// Both values must be finite and greater than zero. Distance is measured
    /// in the same logical-pixel coordinate space as pointer samples.
    pub fn new(min_distance_px: f64, max_duration_ms: f64) -> Result<Self, GestureError> {
        if !min_distance_px.is_finite()
            || min_distance_px <= 0.0
            || !max_duration_ms.is_finite()
            || max_duration_ms <= 0.0
        {
            return Err(GestureError::InvalidSwipeConfig);
        }
        Ok(Self {
            min_distance_px,
            max_duration_ms,
        })
    }

    /// Returns the minimum displacement required for recognition.
    #[must_use]
    pub const fn min_distance_px(self) -> f64 {
        self.min_distance_px
    }

    /// Returns the maximum elapsed time allowed for recognition.
    #[must_use]
    pub const fn max_duration_ms(self) -> f64 {
        self.max_duration_ms
    }
}

/// A recognized swipe, measured from its starting sample to its final sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swipe {
    /// Starting pointer position.
    pub origin: Point2,
    /// Final pointer position.
    pub position: Point2,
    /// Total displacement from origin to final position.
    pub delta: Point2,
    /// Euclidean displacement in logical pixels.
    pub distance_px: f64,
    /// Direction along the dominant displacement axis.
    pub direction: SwipeDirection,
    /// Elapsed host time in milliseconds.
    pub elapsed_ms: f64,
}

/// Recognizes one single-pointer swipe using host-provided samples and time.
///
/// Recognition occurs only when `finish` is called. The displacement must
/// meet the configured minimum distance and the elapsed time must not exceed
/// the configured maximum. Equal thresholds are accepted. A failed recognition
/// ends the attempt and returns `Ok(None)`; invalid samples leave it active so
/// the host can retry or cancel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwipeGesture {
    config: SwipeConfig,
    active: Option<PointerSample>,
}

impl SwipeGesture {
    /// Creates an idle recognizer with explicit thresholds.
    #[must_use]
    pub const fn new(config: SwipeConfig) -> Self {
        Self {
            config,
            active: None,
        }
    }

    /// Returns whether a swipe attempt is active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Begins a swipe attempt from the supplied pointer sample.
    pub fn begin(&mut self, sample: PointerSample) -> Result<(), GestureError> {
        if self.active.is_some() {
            return Err(GestureError::AlreadyActive);
        }
        self.active = Some(sample);
        Ok(())
    }

    /// Finishes the attempt and returns a swipe only when both thresholds pass.
    pub fn finish(&mut self, sample: PointerSample) -> Result<Option<Swipe>, GestureError> {
        let origin = self.active.ok_or(GestureError::NotActive)?;
        let active = ActiveDrag {
            pointer_id: origin.pointer_id,
            origin,
            last: origin,
        };
        validate_next(active, sample)?;

        let delta = origin.position.delta_to(sample.position);
        let distance_px = delta.x.hypot(delta.y);
        let elapsed_ms = sample.timestamp_ms - origin.timestamp_ms;
        if !delta.x.is_finite() || !delta.y.is_finite() || !distance_px.is_finite() {
            return Err(GestureError::InvalidCoordinate);
        }

        self.active = None;
        if distance_px < self.config.min_distance_px || elapsed_ms > self.config.max_duration_ms {
            return Ok(None);
        }

        let direction = if delta.x.abs() >= delta.y.abs() {
            if delta.x < 0.0 {
                SwipeDirection::Left
            } else {
                SwipeDirection::Right
            }
        } else if delta.y < 0.0 {
            SwipeDirection::Up
        } else {
            SwipeDirection::Down
        };

        Ok(Some(Swipe {
            origin: origin.position,
            position: sample.position,
            delta,
            distance_px,
            direction,
            elapsed_ms,
        }))
    }

    /// Cancels an active attempt, returning whether one was cleared.
    pub fn cancel(&mut self) -> bool {
        self.active.take().is_some()
    }
}

#[cfg(test)]
mod swipe_tests {
    use super::{GestureError, PointerSample, SwipeConfig, SwipeDirection, SwipeGesture};

    fn sample(x: f64, y: f64, time: f64) -> PointerSample {
        PointerSample::new(4, x, y, time).expect("valid test sample")
    }

    fn recognizer() -> SwipeGesture {
        SwipeGesture::new(SwipeConfig::new(20.0, 300.0).expect("valid config"))
    }

    #[test]
    fn recognizes_each_cardinal_direction() {
        let cases = [
            (30.0, 0.0, SwipeDirection::Right),
            (-30.0, 0.0, SwipeDirection::Left),
            (0.0, 30.0, SwipeDirection::Down),
            (0.0, -30.0, SwipeDirection::Up),
        ];
        for (x, y, expected) in cases {
            let mut swipe = recognizer();
            swipe.begin(sample(0.0, 0.0, 10.0)).expect("begin swipe");
            let result = swipe
                .finish(sample(x, y, 110.0))
                .expect("finish swipe")
                .expect("recognized swipe");
            assert_eq!(result.direction, expected);
            assert_eq!(result.elapsed_ms, 100.0);
        }
    }

    #[test]
    fn accepts_exact_distance_and_duration_thresholds() {
        let mut swipe = recognizer();
        swipe.begin(sample(0.0, 0.0, 0.0)).expect("begin swipe");
        let result = swipe
            .finish(sample(20.0, 0.0, 300.0))
            .expect("finish swipe");
        assert!(result.is_some());
        assert!(!swipe.is_active());
    }

    #[test]
    fn rejects_short_or_slow_motion_and_resets_attempt() {
        let mut short = recognizer();
        short.begin(sample(0.0, 0.0, 0.0)).expect("begin swipe");
        assert_eq!(short.finish(sample(19.0, 0.0, 100.0)), Ok(None));
        assert!(!short.is_active());

        let mut slow = recognizer();
        slow.begin(sample(0.0, 0.0, 0.0)).expect("begin swipe");
        assert_eq!(slow.finish(sample(30.0, 0.0, 301.0)), Ok(None));
        assert!(!slow.is_active());
    }

    #[test]
    fn invalid_samples_do_not_end_the_attempt() {
        let mut swipe = recognizer();
        swipe.begin(sample(0.0, 0.0, 10.0)).expect("begin swipe");
        assert_eq!(
            swipe.finish(PointerSample::new(5, 30.0, 0.0, 20.0).expect("valid sample")),
            Err(GestureError::PointerMismatch)
        );
        assert!(swipe.is_active());
        assert_eq!(
            swipe.finish(sample(30.0, 0.0, 9.0)),
            Err(GestureError::NonMonotonicTimestamp)
        );
        assert!(swipe.is_active());
    }

    #[test]
    fn cancellation_clears_attempt_and_invalid_config_is_rejected() {
        assert_eq!(
            SwipeConfig::new(0.0, 100.0),
            Err(GestureError::InvalidSwipeConfig)
        );
        assert_eq!(
            SwipeConfig::new(10.0, f64::INFINITY),
            Err(GestureError::InvalidSwipeConfig)
        );
        let mut swipe = recognizer();
        swipe.begin(sample(0.0, 0.0, 0.0)).expect("begin swipe");
        assert!(swipe.cancel());
        assert!(!swipe.cancel());
    }
}

/// Deterministic geometry sampled from an active two-pointer gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoPointerUpdate {
    /// Midpoint between the two active pointers.
    pub centroid: Point2,
    /// Centroid movement from the gesture's starting midpoint.
    pub translation: Point2,
    /// Current distance between the two pointers in logical pixels.
    pub distance_px: f64,
    /// Current distance divided by the starting distance.
    pub scale: f64,
    /// Signed rotation from the starting pointer axis, in radians, normalized to [-pi, pi].
    pub rotation_radians: f64,
    /// Elapsed host time since both pointers were first available.
    pub elapsed_ms: f64,
}

/// Final geometry when either pointer leaves a two-pointer gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoPointerEnd {
    /// Identifier of the pointer that ended the gesture.
    pub released_pointer_id: u64,
    /// Last accepted two-pointer geometry.
    pub update: TwoPointerUpdate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ActiveTwoPointer {
    first_id: u64,
    second_id: u64,
    first: Point2,
    second: Point2,
    origin_centroid: Point2,
    origin_distance: f64,
    origin_angle: f64,
    started_at_ms: f64,
    last_timestamp_ms: f64,
}

/// Tracks two fixed pointer identifiers and reports translation, scale, and
/// rotation. Hosts provide samples and monotonic timestamps; this type owns no
/// event listeners, timers, or platform resources.
///
/// A third pointer is outside this tracker's scope. Losing either tracked
/// pointer ends the pair through finish or cancel.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct TwoPointerGesture {
    active: Option<ActiveTwoPointer>,
}

impl TwoPointerGesture {
    /// Creates an idle two-pointer tracker.
    #[must_use]
    pub const fn new() -> Self {
        Self { active: None }
    }

    /// Returns whether a two-pointer gesture is active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Begins tracking two distinct pointers.
    pub fn begin(
        &mut self,
        first: PointerSample,
        second: PointerSample,
    ) -> Result<TwoPointerUpdate, GestureError> {
        if self.active.is_some() {
            return Err(GestureError::AlreadyActive);
        }
        if first.pointer_id == second.pointer_id {
            return Err(GestureError::InvalidPointerPair);
        }
        let centroid = midpoint(first.position, second.position);
        let axis = first.position.delta_to(second.position);
        let distance = axis.x.hypot(axis.y);
        if !distance.is_finite() {
            return Err(GestureError::InvalidCoordinate);
        }
        if distance == 0.0 {
            return Err(GestureError::InvalidPointerPair);
        }
        let started_at_ms = first.timestamp_ms.max(second.timestamp_ms);
        let active = ActiveTwoPointer {
            first_id: first.pointer_id,
            second_id: second.pointer_id,
            first: first.position,
            second: second.position,
            origin_centroid: centroid,
            origin_distance: distance,
            origin_angle: axis.y.atan2(axis.x),
            started_at_ms,
            last_timestamp_ms: started_at_ms,
        };
        let update = two_pointer_output(active, started_at_ms)?;
        self.active = Some(active);
        Ok(update)
    }

    /// Accepts a sample for either tracked pointer and returns current geometry.
    pub fn update(&mut self, sample: PointerSample) -> Result<TwoPointerUpdate, GestureError> {
        let mut active = self.active.ok_or(GestureError::NotActive)?;
        if sample.timestamp_ms < active.last_timestamp_ms {
            return Err(GestureError::NonMonotonicTimestamp);
        }
        if sample.pointer_id == active.first_id {
            active.first = sample.position;
        } else if sample.pointer_id == active.second_id {
            active.second = sample.position;
        } else {
            return Err(GestureError::PointerMismatch);
        }
        active.last_timestamp_ms = sample.timestamp_ms;
        let output = two_pointer_output(active, sample.timestamp_ms)?;
        self.active = Some(active);
        Ok(output)
    }

    /// Ends the pair when one tracked pointer is released.
    pub fn finish(&mut self, released_pointer_id: u64) -> Result<TwoPointerEnd, GestureError> {
        let active = self.active.ok_or(GestureError::NotActive)?;
        if released_pointer_id != active.first_id && released_pointer_id != active.second_id {
            return Err(GestureError::PointerMismatch);
        }
        let update = two_pointer_output(active, active.last_timestamp_ms)?;
        self.active = None;
        Ok(TwoPointerEnd {
            released_pointer_id,
            update,
        })
    }

    /// Cancels the pair, returning whether an active gesture was cleared.
    pub fn cancel(&mut self) -> bool {
        self.active.take().is_some()
    }
}

fn midpoint(first: Point2, second: Point2) -> Point2 {
    Point2 {
        x: first.x / 2.0 + second.x / 2.0,
        y: first.y / 2.0 + second.y / 2.0,
    }
}

fn two_pointer_output(
    active: ActiveTwoPointer,
    timestamp_ms: f64,
) -> Result<TwoPointerUpdate, GestureError> {
    let centroid = midpoint(active.first, active.second);
    let axis = active.first.delta_to(active.second);
    let distance_px = axis.x.hypot(axis.y);
    let scale = distance_px / active.origin_distance;
    let angle = axis.y.atan2(axis.x);
    let angle_delta = angle - active.origin_angle;
    let rotation = angle_delta.sin().atan2(angle_delta.cos());
    let translation = active.origin_centroid.delta_to(centroid);
    if !distance_px.is_finite()
        || !scale.is_finite()
        || !translation.x.is_finite()
        || !translation.y.is_finite()
    {
        return Err(GestureError::InvalidCoordinate);
    }
    Ok(TwoPointerUpdate {
        centroid,
        translation,
        distance_px,
        scale,
        rotation_radians: rotation,
        elapsed_ms: timestamp_ms - active.started_at_ms,
    })
}

#[cfg(test)]
mod two_pointer_tests {
    use super::{GestureError, PointerSample, TwoPointerGesture};

    fn sample(id: u64, x: f64, y: f64, time: f64) -> PointerSample {
        PointerSample::new(id, x, y, time).expect("valid sample")
    }

    #[test]
    fn reports_translation_scale_and_rotation() {
        let mut gesture = TwoPointerGesture::new();
        let initial = gesture
            .begin(sample(1, 0.0, 0.0, 0.0), sample(2, 10.0, 0.0, 0.0))
            .expect("begin pair");
        assert_eq!(initial.scale, 1.0);
        let update = gesture
            .update(sample(2, 0.0, 20.0, 25.0))
            .expect("move second pointer");
        assert_eq!(update.centroid.x(), 0.0);
        assert_eq!(update.centroid.y(), 10.0);
        assert_eq!(update.translation.x(), -5.0);
        assert_eq!(update.translation.y(), 10.0);
        assert_eq!(update.scale, 2.0);
        assert!((update.rotation_radians - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!(update.elapsed_ms, 25.0);
    }

    #[test]
    fn finish_clears_pair_and_reports_released_pointer() {
        let mut gesture = TwoPointerGesture::new();
        gesture
            .begin(sample(1, 0.0, 0.0, 0.0), sample(2, 10.0, 0.0, 0.0))
            .expect("begin pair");
        let ended = gesture.finish(2).expect("finish pair");
        assert_eq!(ended.released_pointer_id, 2);
        assert!(!gesture.is_active());
    }

    #[test]
    fn rejects_invalid_pair_and_unknown_or_older_samples_without_mutation() {
        let mut gesture = TwoPointerGesture::new();
        assert_eq!(
            gesture.begin(sample(1, 0.0, 0.0, 0.0), sample(1, 10.0, 0.0, 0.0)),
            Err(GestureError::InvalidPointerPair)
        );
        gesture
            .begin(sample(1, 0.0, 0.0, 1.0), sample(2, 10.0, 0.0, 2.0))
            .expect("begin pair");
        assert_eq!(
            gesture.update(sample(3, 5.0, 5.0, 3.0)),
            Err(GestureError::PointerMismatch)
        );
        assert_eq!(
            gesture.update(sample(1, 1.0, 0.0, 1.0)),
            Err(GestureError::NonMonotonicTimestamp)
        );
        assert!(gesture.is_active());
    }

    #[test]
    fn cancellation_allows_a_new_pair() {
        let mut gesture = TwoPointerGesture::new();
        gesture
            .begin(sample(1, 0.0, 0.0, 0.0), sample(2, 10.0, 0.0, 0.0))
            .expect("begin pair");
        assert!(gesture.cancel());
        assert!(!gesture.cancel());
        gesture
            .begin(sample(3, 0.0, 0.0, 1.0), sample(4, 0.0, 10.0, 1.0))
            .expect("begin replacement pair");
        assert!(gesture.is_active());
    }
}

#![forbid(unsafe_code)]
//! Platform-neutral, deterministic pointer and drag primitives.
//!
//! Hosts translate native pointer or touch events into PointerSample values
//! and supply monotonic timestamps. Coordinates use the host's consistent
//! logical-pixel space; this crate does not listen for events or own a clock.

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
}

impl std::fmt::Display for GestureError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCoordinate => formatter.write_str("pointer coordinates must be finite"),
            Self::InvalidTimestamp => {
                formatter.write_str("pointer timestamp must be finite and non-negative")
            },
            Self::AlreadyActive => formatter.write_str("a drag is already active"),
            Self::NotActive => formatter.write_str("no drag is active"),
            Self::PointerMismatch => formatter.write_str("pointer does not own the active drag"),
            Self::NonMonotonicTimestamp => {
                formatter.write_str("pointer timestamps must be monotonic")
            },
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

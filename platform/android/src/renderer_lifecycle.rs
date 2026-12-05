//! Host-testable lifecycle and backpressure contract for the Android GLES 3 backend.
//!
//! This module contains no Android bindings or unsafe code. The EGL/GLES
//! implementation will consume this state machine from the Android-only
//! renderer module.

use katang_render::RenderSize;

/// Lifecycle state of an Android render target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererState {
    /// No native window or EGL surface is attached.
    Detached,
    /// A valid surface is attached and may accept one frame submission.
    Ready(RenderSize),
    /// The surface is retained but must not receive frame submissions.
    Suspended(RenderSize),
}

/// Identifier for the single outstanding GPU submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SubmissionId(u64);

impl SubmissionId {
    /// Returns the monotonically allocated submission number.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Errors returned by the renderer lifecycle contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererLifecycleError {
    /// An operation requires an attached surface.
    Detached,
    /// A render target must have non-zero physical pixel dimensions.
    InvalidSize,
    /// The requested transition is not valid in the current state.
    InvalidTransition,
    /// A frame is already in flight; no second frame may be queued.
    SubmissionInFlight,
    /// The completion does not identify the outstanding submission.
    UnknownSubmission,
    /// Submission identifiers have been exhausted.
    SubmissionIdsExhausted,
}

impl std::fmt::Display for RendererLifecycleError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Detached => formatter.write_str("renderer has no attached surface"),
            Self::InvalidSize => formatter.write_str("render target dimensions must be non-zero"),
            Self::InvalidTransition => formatter.write_str("invalid renderer lifecycle transition"),
            Self::SubmissionInFlight => {
                formatter.write_str("a frame submission is already in flight")
            }
            Self::UnknownSubmission => {
                formatter.write_str("submission does not match the outstanding frame")
            }
            Self::SubmissionIdsExhausted => {
                formatter.write_str("renderer submission identifiers exhausted")
            }
        }
    }
}

impl std::error::Error for RendererLifecycleError {}

/// Deterministic lifecycle state machine enforcing one outstanding submission.
///
/// EGL/GLES calls remain in the Android-specific implementation. This type
/// makes surface transitions and bounded submission behavior testable on any
/// host without an Android device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RendererLifecycle {
    state: RendererState,
    next_submission: u64,
    in_flight: Option<SubmissionId>,
}

impl Default for RendererLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl RendererLifecycle {
    /// Creates a detached renderer lifecycle.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: RendererState::Detached,
            next_submission: 1,
            in_flight: None,
        }
    }

    /// Returns the current surface lifecycle state.
    #[must_use]
    pub const fn state(&self) -> RendererState {
        self.state
    }

    /// Returns the outstanding submission, if one exists.
    #[must_use]
    pub const fn in_flight(&self) -> Option<SubmissionId> {
        self.in_flight
    }

    /// Attaches a new non-zero physical-pixel render target.
    pub fn attach(&mut self, size: RenderSize) -> Result<(), RendererLifecycleError> {
        if self.state != RendererState::Detached {
            return Err(RendererLifecycleError::InvalidTransition);
        }
        validate_size(size)?;
        self.state = RendererState::Ready(size);
        Ok(())
    }

    /// Updates the physical-pixel dimensions without mutating in-flight work.
    pub fn resize(&mut self, size: RenderSize) -> Result<(), RendererLifecycleError> {
        validate_size(size)?;
        if self.in_flight.is_some() {
            return Err(RendererLifecycleError::SubmissionInFlight);
        }
        self.state = match self.state {
            RendererState::Ready(_) => RendererState::Ready(size),
            RendererState::Suspended(_) => RendererState::Suspended(size),
            RendererState::Detached => return Err(RendererLifecycleError::Detached),
        };
        Ok(())
    }

    /// Updates the target dimensions after a native surface has been recreated.
    ///
    /// The current ready/suspended state is preserved. A recreation cannot
    /// invalidate an outstanding frame submission.
    pub fn recreate_surface(&mut self, size: RenderSize) -> Result<(), RendererLifecycleError> {
        validate_size(size)?;
        if self.in_flight.is_some() {
            return Err(RendererLifecycleError::SubmissionInFlight);
        }
        self.state = match self.state {
            RendererState::Ready(_) => RendererState::Ready(size),
            RendererState::Suspended(_) => RendererState::Suspended(size),
            RendererState::Detached => return Err(RendererLifecycleError::Detached),
        };
        Ok(())
    }

    /// Stops new submissions while retaining the attached surface dimensions.
    pub fn suspend(&mut self) -> Result<(), RendererLifecycleError> {
        if self.in_flight.is_some() {
            return Err(RendererLifecycleError::SubmissionInFlight);
        }
        self.state = match self.state {
            RendererState::Ready(size) => RendererState::Suspended(size),
            RendererState::Suspended(_) => return Ok(()),
            RendererState::Detached => return Err(RendererLifecycleError::Detached),
        };
        Ok(())
    }

    /// Re-enables submissions after suspension.
    pub fn resume(&mut self) -> Result<(), RendererLifecycleError> {
        self.state = match self.state {
            RendererState::Suspended(size) => RendererState::Ready(size),
            RendererState::Ready(_) => return Ok(()),
            RendererState::Detached => return Err(RendererLifecycleError::Detached),
        };
        Ok(())
    }

    /// Detaches the surface after all submitted work has completed.
    pub fn detach(&mut self) -> Result<(), RendererLifecycleError> {
        if self.in_flight.is_some() {
            return Err(RendererLifecycleError::SubmissionInFlight);
        }
        if self.state == RendererState::Detached {
            return Ok(());
        }
        self.state = RendererState::Detached;
        Ok(())
    }

    /// Reserves the sole in-flight slot for a frame submission.
    pub fn begin_submission(&mut self) -> Result<SubmissionId, RendererLifecycleError> {
        if self.in_flight.is_some() {
            return Err(RendererLifecycleError::SubmissionInFlight);
        }
        if !matches!(self.state, RendererState::Ready(_)) {
            return Err(if self.state == RendererState::Detached {
                RendererLifecycleError::Detached
            } else {
                RendererLifecycleError::InvalidTransition
            });
        }
        let id = SubmissionId(self.next_submission);
        self.next_submission = self
            .next_submission
            .checked_add(1)
            .ok_or(RendererLifecycleError::SubmissionIdsExhausted)?;
        self.in_flight = Some(id);
        Ok(id)
    }

    /// Releases the in-flight slot after the backend observes completion.
    pub fn complete_submission(&mut self, id: SubmissionId) -> Result<(), RendererLifecycleError> {
        if self.in_flight != Some(id) {
            return Err(RendererLifecycleError::UnknownSubmission);
        }
        self.in_flight = None;
        Ok(())
    }
}

fn validate_size(size: RenderSize) -> Result<(), RendererLifecycleError> {
    if size.width == 0 || size.height == 0 {
        return Err(RendererLifecycleError::InvalidSize);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{RendererLifecycle, RendererLifecycleError, RendererState};
    use katang_render::RenderSize;

    fn size(width: u32, height: u32) -> RenderSize {
        RenderSize::new(width, height)
    }

    #[test]
    fn attach_resize_suspend_resume_and_detach() {
        let mut renderer = RendererLifecycle::new();
        renderer.attach(size(640, 480)).expect("attach");
        assert_eq!(renderer.state(), RendererState::Ready(size(640, 480)));
        renderer.resize(size(800, 600)).expect("resize");
        renderer.suspend().expect("suspend");
        assert_eq!(renderer.state(), RendererState::Suspended(size(800, 600)));
        renderer
            .resize(size(1024, 768))
            .expect("resize while suspended");
        renderer.resume().expect("resume");
        assert_eq!(renderer.state(), RendererState::Ready(size(1024, 768)));
        renderer.detach().expect("detach");
        assert_eq!(renderer.state(), RendererState::Detached);
    }

    #[test]
    fn rejects_zero_sized_targets() {
        let mut renderer = RendererLifecycle::new();
        assert_eq!(
            renderer.attach(size(0, 480)),
            Err(RendererLifecycleError::InvalidSize)
        );
    }

    #[test]
    fn allows_only_one_outstanding_submission() {
        let mut renderer = RendererLifecycle::new();
        renderer.attach(size(10, 10)).expect("attach");
        let first = renderer.begin_submission().expect("first submission");
        assert_eq!(
            renderer.begin_submission(),
            Err(RendererLifecycleError::SubmissionInFlight)
        );
        renderer.complete_submission(first).expect("complete");
        assert!(renderer.begin_submission().is_ok());
    }

    #[test]
    fn refuses_surface_mutation_while_submission_is_in_flight() {
        let mut renderer = RendererLifecycle::new();
        renderer.attach(size(10, 10)).expect("attach");
        let submission = renderer.begin_submission().expect("submit");
        assert_eq!(
            renderer.resize(size(20, 20)),
            Err(RendererLifecycleError::SubmissionInFlight)
        );
        assert_eq!(
            renderer.suspend(),
            Err(RendererLifecycleError::SubmissionInFlight)
        );
        assert_eq!(
            renderer.detach(),
            Err(RendererLifecycleError::SubmissionInFlight)
        );
        renderer.complete_submission(submission).expect("complete");
    }

    #[test]
    fn recreates_surface_without_changing_suspended_state() {
        let mut renderer = RendererLifecycle::new();
        renderer.attach(size(10, 10)).expect("attach");
        renderer.suspend().expect("suspend");
        renderer
            .recreate_surface(size(20, 30))
            .expect("recreate");
        assert_eq!(renderer.state(), RendererState::Suspended(size(20, 30)));
        renderer.resume().expect("resume");
        assert_eq!(renderer.state(), RendererState::Ready(size(20, 30)));
    }

    #[test]
    fn refuses_surface_recreation_while_submission_is_in_flight() {
        let mut renderer = RendererLifecycle::new();
        renderer.attach(size(10, 10)).expect("attach");
        let submission = renderer.begin_submission().expect("submit");
        assert_eq!(
            renderer.recreate_surface(size(20, 20)),
            Err(RendererLifecycleError::SubmissionInFlight)
        );
        renderer.complete_submission(submission).expect("complete");
    }

    #[test]
    fn rejects_stale_or_unknown_completion() {
        let mut renderer = RendererLifecycle::new();
        renderer.attach(size(10, 10)).expect("attach");
        let submission = renderer.begin_submission().expect("submit");
        assert_eq!(
            renderer.complete_submission(super::SubmissionId(submission.get() + 1)),
            Err(RendererLifecycleError::UnknownSubmission)
        );
        renderer.complete_submission(submission).expect("complete");
    }

    #[test]
    fn suspended_renderer_does_not_accept_submissions() {
        let mut renderer = RendererLifecycle::new();
        renderer.attach(size(10, 10)).expect("attach");
        renderer.suspend().expect("suspend");
        assert_eq!(
            renderer.begin_submission(),
            Err(RendererLifecycleError::InvalidTransition)
        );
    }
}

#![forbid(unsafe_code)]
//! Browser-independent animation lifecycle and deterministic time progression.
//!
//! The host owns the frame loop and supplies timestamps from one monotonic clock
//! domain. All timestamps passed to an animation must use the same unit
//! (milliseconds) and clock origin. The core does not create timers, threads, or
//! platform callbacks.
//!
//! # Basic lifecycle
//!
//! ```
//! use katang_core::{Animation, AnimationConfig, AnimationState};
//!
//! let mut animation = Animation::new(AnimationConfig::new(800.0).with_delay(100.0));
//! animation.play(1_000.0);
//! assert_eq!(animation.state(), AnimationState::Scheduled);
//! assert!(animation.tick(1_050.0).is_none());
//! let frame = animation.tick(1_500.0).expect("delay has elapsed");
//! assert!((frame.progress - 0.5).abs() < f64::EPSILON);
//! ```
//!
//! Non-finite timestamps are ignored. Invalid or negative duration and delay
//! values are normalized to zero. A zero-duration animation completes on its
//! first accepted tick. See [`AnimationDriver`] for the interface used by the
//! scheduler.

mod motion;
pub use motion::{
    MotionImportance, MotionPolicy, MotionPreference, MotionSettings, ReducedMotionBehavior,
};

/// The lifecycle state of an animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationState {
    /// Created but not started.
    Idle,
    /// Waiting for its configured delay.
    Scheduled,
    /// Actively progressing.
    Running,
    /// Temporarily stopped while preserving progress.
    Paused,
    /// Reached its terminal progress.
    Completed,
    /// Explicitly cancelled.
    Cancelled,
}

/// Immutable configuration for a basic one-shot animation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationConfig {
    /// Duration in milliseconds.
    pub duration_ms: f64,
    /// Delay before progression begins, in milliseconds.
    pub delay_ms: f64,
}

impl AnimationConfig {
    /// Creates a configuration with no delay.
    ///
    /// Invalid or non-finite durations are normalized to zero.
    #[must_use]
    pub fn new(duration_ms: f64) -> Self {
        Self {
            duration_ms: if duration_ms.is_finite() {
                duration_ms.max(0.0)
            } else {
                0.0
            },
            delay_ms: 0.0,
        }
    }

    /// Sets a non-negative finite delay.
    #[must_use]
    pub fn with_delay(mut self, delay_ms: f64) -> Self {
        self.delay_ms = if delay_ms.is_finite() {
            delay_ms.max(0.0)
        } else {
            0.0
        };
        self
    }
}

fn normalize_non_negative(value: f64) -> f64 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// A sampled animation frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationFrame {
    /// Raw normalized progress in the inclusive range 0.0..=1.0.
    pub progress: f64,
    /// Elapsed active time in milliseconds, excluding delay.
    pub elapsed_ms: f64,
    /// Whether this sample completed the animation.
    pub completed: bool,
}

/// A deterministic, browser-independent one-shot animation.
#[derive(Debug, Clone, Copy)]
pub struct Animation {
    config: AnimationConfig,
    state: AnimationState,
    started_at_ms: Option<f64>,
    paused_at_ms: Option<f64>,
    paused_total_ms: f64,
    last_frame: Option<AnimationFrame>,
}

impl Animation {
    /// Creates an idle animation.
    ///
    /// Duration and delay are normalized to finite, non-negative values even
    /// when the public configuration fields were initialized directly.
    #[must_use]
    pub fn new(mut config: AnimationConfig) -> Self {
        // AnimationConfig has public fields for ergonomic construction, so
        // normalize them again at this boundary to preserve runtime invariants.
        config.duration_ms = normalize_non_negative(config.duration_ms);
        config.delay_ms = normalize_non_negative(config.delay_ms);

        Self {
            config,
            state: AnimationState::Idle,
            started_at_ms: None,
            paused_at_ms: None,
            paused_total_ms: 0.0,
            last_frame: None,
        }
    }

    /// Returns the current lifecycle state.
    #[must_use]
    pub fn state(&self) -> AnimationState {
        self.state
    }

    /// Starts or schedules the animation at a monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) {
        if !now_ms.is_finite() || self.state == AnimationState::Running {
            return;
        }
        self.started_at_ms = Some(now_ms);
        self.paused_at_ms = None;
        self.paused_total_ms = 0.0;
        self.last_frame = None;
        self.state = if self.config.delay_ms > 0.0 {
            AnimationState::Scheduled
        } else {
            AnimationState::Running
        };
    }

    /// Pauses a running or scheduled animation.
    pub fn pause(&mut self, now_ms: f64) {
        if now_ms.is_finite()
            && matches!(
                self.state,
                AnimationState::Running | AnimationState::Scheduled
            )
        {
            self.paused_at_ms = Some(now_ms);
            self.state = AnimationState::Paused;
        }
    }

    /// Resumes a paused animation, accounting for paused time.
    pub fn resume(&mut self, now_ms: f64) {
        if !now_ms.is_finite() || self.state != AnimationState::Paused {
            return;
        }
        if let Some(paused_at) = self.paused_at_ms.take() {
            self.paused_total_ms += (now_ms - paused_at).max(0.0);
        }
        self.state = AnimationState::Running;
    }

    /// Cancels the animation.
    pub fn cancel(&mut self) {
        self.state = AnimationState::Cancelled;
        self.paused_at_ms = None;
    }

    /// Resets the animation to its initial idle state.
    pub fn reset(&mut self) {
        self.state = AnimationState::Idle;
        self.started_at_ms = None;
        self.paused_at_ms = None;
        self.paused_total_ms = 0.0;
        self.last_frame = None;
    }

    /// Advances the animation using a monotonic timestamp in milliseconds.
    ///
    /// Returns None when the animation is not currently scheduled or running.
    pub fn tick(&mut self, now_ms: f64) -> Option<AnimationFrame> {
        if !now_ms.is_finite()
            || !matches!(
                self.state,
                AnimationState::Scheduled | AnimationState::Running
            )
        {
            return None;
        }
        let started_at = self.started_at_ms?;
        let elapsed_since_start = (now_ms - started_at - self.paused_total_ms).max(0.0);
        if elapsed_since_start < self.config.delay_ms {
            self.state = AnimationState::Scheduled;
            return None;
        }
        self.state = AnimationState::Running;
        let elapsed_ms = elapsed_since_start - self.config.delay_ms;
        let progress = if self.config.duration_ms == 0.0 {
            1.0
        } else {
            (elapsed_ms / self.config.duration_ms).clamp(0.0, 1.0)
        };
        let completed = progress >= 1.0;
        let frame = AnimationFrame {
            progress,
            elapsed_ms: elapsed_ms.min(self.config.duration_ms),
            completed,
        };
        self.last_frame = Some(frame);
        if completed {
            self.state = AnimationState::Completed;
        }
        Some(frame)
    }

    /// Returns the most recently produced frame, if any.
    #[must_use]
    pub fn last_frame(&self) -> Option<AnimationFrame> {
        self.last_frame
    }
}

/// Operations required by the generic animation scheduler.
///
/// Implement this trait for a renderer-independent animation type to make it
/// schedulable. Frame values are returned by value so hosts can consume samples
/// without borrowing scheduler internals.
pub trait AnimationDriver {
    /// The value produced by one animation tick.
    type Frame;
    /// Returns the current lifecycle state.
    fn state(&self) -> AnimationState;
    /// Starts the animation at a monotonic timestamp in milliseconds.
    fn play(&mut self, now_ms: f64);
    /// Pauses the animation at a monotonic timestamp in milliseconds.
    fn pause(&mut self, now_ms: f64);
    /// Resumes the animation at a monotonic timestamp in milliseconds.
    fn resume(&mut self, now_ms: f64);
    /// Cancels the animation.
    fn cancel(&mut self);
    /// Resets the animation to its initial state.
    fn reset(&mut self);
    /// Advances the animation and returns a frame when one is available.
    fn tick(&mut self, now_ms: f64) -> Option<Self::Frame>;
}

impl AnimationDriver for Animation {
    type Frame = AnimationFrame;
    fn state(&self) -> AnimationState {
        Animation::state(self)
    }
    fn play(&mut self, now_ms: f64) {
        Animation::play(self, now_ms);
    }
    fn pause(&mut self, now_ms: f64) {
        Animation::pause(self, now_ms);
    }
    fn resume(&mut self, now_ms: f64) {
        Animation::resume(self, now_ms);
    }
    fn cancel(&mut self) {
        Animation::cancel(self);
    }
    fn reset(&mut self) {
        Animation::reset(self);
    }
    fn tick(&mut self, now_ms: f64) -> Option<Self::Frame> {
        Animation::tick(self, now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::{Animation, AnimationConfig, AnimationState};

    #[test]
    fn progresses_deterministically() {
        let mut animation = Animation::new(AnimationConfig::new(800.0));
        animation.play(100.0);
        let frame = animation.tick(500.0).expect("running animation");
        assert!((frame.progress - 0.5).abs() < f64::EPSILON);
        assert_eq!(animation.state(), AnimationState::Running);
    }

    #[test]
    fn honors_delay() {
        let mut animation = Animation::new(AnimationConfig::new(100.0).with_delay(50.0));
        animation.play(0.0);
        assert!(animation.tick(25.0).is_none());
        let frame = animation.tick(100.0).expect("delay elapsed");
        assert!((frame.progress - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn completes_zero_duration_animation() {
        let mut animation = Animation::new(AnimationConfig::new(0.0));
        animation.play(0.0);
        let frame = animation.tick(0.0).expect("zero duration frame");
        assert!(frame.completed);
        assert_eq!(animation.state(), AnimationState::Completed);
    }

    #[test]
    fn direct_config_construction_preserves_finite_non_negative_invariants() {
        for duration_ms in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            let mut animation = Animation::new(AnimationConfig {
                duration_ms,
                delay_ms: 0.0,
            });
            animation.play(0.0);
            let frame = animation.tick(0.0).expect("normalized zero duration");
            assert_eq!(frame.progress, 1.0);
            assert!(frame.completed);
        }

        for delay_ms in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            let mut animation = Animation::new(AnimationConfig {
                duration_ms: 100.0,
                delay_ms,
            });
            animation.play(0.0);
            let frame = animation.tick(50.0).expect("normalized zero delay");
            assert_eq!(frame.progress, 0.5);
        }
    }

    #[test]
    fn pause_and_resume_excludes_paused_time() {
        let mut animation = Animation::new(AnimationConfig::new(100.0));
        animation.play(0.0);
        animation.pause(25.0);
        animation.resume(75.0);
        let frame = animation.tick(100.0).expect("resumed frame");
        assert!((frame.progress - 0.5).abs() < f64::EPSILON);
    }
}

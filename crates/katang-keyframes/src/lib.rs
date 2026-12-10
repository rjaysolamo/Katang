#![forbid(unsafe_code)]
//! Typed, deterministic keyframe tracks with per-segment easing and playback composition.

//! Typed, deterministic keyframe tracks with per-segment easing and playback composition.
//!
//! Keyframe positions are absolute offsets in milliseconds from the start of
//! one iteration. The first keyframe must be at zero; later keyframes must be
//! finite and strictly increasing. Each keyframe's `ease_to_next` controls
//! only the segment that begins at that keyframe.
//!
//! The host owns the monotonic clock and calls `tick` with timestamps in the
//! same millisecond clock domain used by `play`, `pause`, and `resume`.
//! Repeats are additional iterations after the first. Alternating playback
//! reverses every odd-numbered iteration; the final completed sample is the
//! track's terminal endpoint.
//!
//! # Example
//!
//! ```
//! use katang_easing::Ease;
//! use katang_keyframes::{Keyframe, KeyframeTrack, PlaybackConfig};
//!
//! let mut track = KeyframeTrack::new(vec![
//!     Keyframe::new(0.0, 0.0_f64, Ease::OutCubic),
//!     Keyframe::new(100.0, 10.0, Ease::Linear),
//!     Keyframe::new(200.0, 20.0, Ease::Linear),
//! ])?
//! .with_playback(PlaybackConfig { repeat_count: 1, alternate: true })?;
//! track.play(1_000.0);
//! let frame = track.tick(1_050.0).expect("active track");
//! assert!(frame.value > 0.0);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
use katang_core::{AnimationDriver, AnimationState};
use katang_easing::Ease;
use katang_interpolate::Interpolate;

/// One value on a keyframe track. Easing controls the segment starting here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keyframe<T> {
    /// Position on the track in milliseconds.
    pub at_ms: f64,
    /// Typed value at this point.
    pub value: T,
    /// Easing applied from this keyframe to the next one.
    pub ease_to_next: Ease,
}

impl<T> Keyframe<T> {
    /// Creates a keyframe at an absolute track offset.
    #[must_use]
    pub const fn new(at_ms: f64, value: T, ease_to_next: Ease) -> Self {
        Self {
            at_ms,
            value,
            ease_to_next,
        }
    }
}

/// Repeat and alternate-direction behavior for a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlaybackConfig {
    /// Number of additional plays after the first play.
    pub repeat_count: u32,
    /// Reverse direction on every other play.
    pub alternate: bool,
}

/// Errors returned when a keyframe track is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyframeError {
    /// A track needs at least two keyframes.
    TooFewKeyframes,
    /// Keyframe times must be finite, non-negative, and strictly increasing from zero.
    InvalidKeyframeTime,
    /// Playback duration overflows the supported timestamp range.
    InvalidPlayback,
}

/// A sampled keyframe track value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyframeFrame<T> {
    /// Interpolated value for this sample.
    pub value: T,
    /// Progress through the current iteration, from zero to one.
    pub progress: f64,
    /// Zero-based iteration number.
    pub iteration: u32,
    /// Whether this iteration is playing in reverse.
    pub reversed: bool,
    /// Whether the complete track has finished.
    pub completed: bool,
}

/// A typed sequence of keyframes with deterministic repeat and reverse playback.
///
/// Keyframe times are offsets from the beginning of the track. The first keyframe
/// must be at zero and all subsequent times must be strictly increasing.
#[derive(Debug, Clone)]
pub struct KeyframeTrack<T: Interpolate> {
    keyframes: Vec<Keyframe<T>>,
    playback: PlaybackConfig,
    duration_ms: f64,
    state: AnimationState,
    started_at_ms: Option<f64>,
    paused_at_ms: Option<f64>,
    paused_total_ms: f64,
    last_tick_ms: Option<f64>,
}

impl<T: Interpolate> KeyframeTrack<T> {
    /// Creates a track from at least two ordered keyframes.
    pub fn new(keyframes: Vec<Keyframe<T>>) -> Result<Self, KeyframeError> {
        if keyframes.len() < 2 {
            return Err(KeyframeError::TooFewKeyframes);
        }
        if keyframes[0].at_ms != 0.0 {
            return Err(KeyframeError::InvalidKeyframeTime);
        }
        let mut previous = -1.0;
        for frame in &keyframes {
            if !frame.at_ms.is_finite() || frame.at_ms < 0.0 || frame.at_ms <= previous {
                return Err(KeyframeError::InvalidKeyframeTime);
            }
            previous = frame.at_ms;
        }
        Ok(Self {
            duration_ms: keyframes[keyframes.len() - 1].at_ms,
            keyframes,
            playback: PlaybackConfig::default(),
            state: AnimationState::Idle,
            started_at_ms: None,
            paused_at_ms: None,
            paused_total_ms: 0.0,
            last_tick_ms: None,
        })
    }

    /// Configures repeat count and optional alternating reverse playback.
    pub fn with_playback(mut self, playback: PlaybackConfig) -> Result<Self, KeyframeError> {
        let iterations = f64::from(playback.repeat_count) + 1.0;
        if !(self.duration_ms * iterations).is_finite() {
            return Err(KeyframeError::InvalidPlayback);
        }
        self.playback = playback;
        Ok(self)
    }

    /// Returns the track duration in milliseconds.
    #[must_use]
    pub fn duration_ms(&self) -> f64 {
        self.duration_ms
    }

    /// Returns the lifecycle state.
    #[must_use]
    pub fn state(&self) -> AnimationState {
        self.state
    }

    /// Starts or restarts the track at a monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) {
        if !now_ms.is_finite() || self.state == AnimationState::Running {
            return;
        }
        self.started_at_ms = Some(now_ms);
        self.paused_at_ms = None;
        self.paused_total_ms = 0.0;
        self.last_tick_ms = None;
        self.state = AnimationState::Running;
    }

    /// Pauses the track while preserving its elapsed time.
    pub fn pause(&mut self, now_ms: f64) {
        if now_ms.is_finite()
            && self.state == AnimationState::Running
            && self.started_at_ms.is_some_and(|started| now_ms >= started)
            && self.last_tick_ms.map_or(true, |last| now_ms >= last)
        {
            self.paused_at_ms = Some(now_ms);
            self.last_tick_ms = Some(now_ms);
            self.state = AnimationState::Paused;
        }
    }

    /// Resumes a paused track and excludes paused time from playback.
    pub fn resume(&mut self, now_ms: f64) {
        if !now_ms.is_finite() || self.state != AnimationState::Paused {
            return;
        }
        if let Some(paused_at) = self.paused_at_ms.take() {
            if now_ms < paused_at {
                self.paused_at_ms = Some(paused_at);
                return;
            }
            self.paused_total_ms += now_ms - paused_at;
            self.last_tick_ms = Some(now_ms);
        }
        self.state = AnimationState::Running;
    }

    /// Cancels playback.
    pub fn cancel(&mut self) {
        self.state = AnimationState::Cancelled;
        self.paused_at_ms = None;
    }

    /// Resets the track to its initial idle state.
    pub fn reset(&mut self) {
        self.state = AnimationState::Idle;
        self.started_at_ms = None;
        self.paused_at_ms = None;
        self.paused_total_ms = 0.0;
        self.last_tick_ms = None;
    }

    /// Samples the track at a monotonic timestamp.
    ///
    /// Returns None outside active playback or for invalid/backwards timestamps.
    pub fn tick(&mut self, now_ms: f64) -> Option<KeyframeFrame<T>> {
        if !now_ms.is_finite() || self.state != AnimationState::Running {
            return None;
        }
        if self.last_tick_ms.is_some_and(|last| now_ms < last) {
            return None;
        }
        let started_at = self.started_at_ms?;
        if now_ms < started_at {
            return None;
        }
        let elapsed = (now_ms - started_at - self.paused_total_ms).max(0.0);
        self.last_tick_ms = Some(now_ms);

        let total_duration = self.duration_ms * (f64::from(self.playback.repeat_count) + 1.0);
        let completed = elapsed >= total_duration;
        let iteration = if completed {
            self.playback.repeat_count
        } else {
            (elapsed / self.duration_ms).floor() as u32
        };
        let local_time = if completed {
            self.duration_ms
        } else {
            elapsed - f64::from(iteration) * self.duration_ms
        };
        let reversed = self.playback.alternate && iteration % 2 == 1;
        let track_time = if reversed {
            self.duration_ms - local_time
        } else {
            local_time
        };
        let value = self.sample_at(track_time);
        if completed {
            self.state = AnimationState::Completed;
        }
        Some(KeyframeFrame {
            value,
            progress: (local_time / self.duration_ms).clamp(0.0, 1.0),
            iteration,
            reversed,
            completed,
        })
    }

    fn sample_at(&self, time_ms: f64) -> T {
        if time_ms <= 0.0 {
            return self.keyframes[0].value;
        }
        if time_ms >= self.duration_ms {
            return self.keyframes[self.keyframes.len() - 1].value;
        }
        let upper = self
            .keyframes
            .partition_point(|frame| frame.at_ms <= time_ms);
        let from = self.keyframes[upper - 1];
        let to = self.keyframes[upper];
        let segment_progress = (time_ms - from.at_ms) / (to.at_ms - from.at_ms);
        T::interpolate(
            from.value,
            to.value,
            from.ease_to_next.sample(segment_progress),
        )
    }
}

impl<T: Interpolate> AnimationDriver for KeyframeTrack<T> {
    type Frame = KeyframeFrame<T>;
    fn state(&self) -> AnimationState {
        KeyframeTrack::state(self)
    }
    fn play(&mut self, now_ms: f64) {
        KeyframeTrack::play(self, now_ms);
    }
    fn pause(&mut self, now_ms: f64) {
        KeyframeTrack::pause(self, now_ms);
    }
    fn resume(&mut self, now_ms: f64) {
        KeyframeTrack::resume(self, now_ms);
    }
    fn cancel(&mut self) {
        KeyframeTrack::cancel(self);
    }
    fn reset(&mut self) {
        KeyframeTrack::reset(self);
    }
    fn tick(&mut self, now_ms: f64) -> Option<Self::Frame> {
        KeyframeTrack::tick(self, now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::{Keyframe, KeyframeError, KeyframeTrack, PlaybackConfig};
    use katang_core::{AnimationDriver, AnimationState};
    use katang_easing::Ease;

    fn track() -> KeyframeTrack<f64> {
        KeyframeTrack::new(vec![
            Keyframe::new(0.0, 0.0, Ease::InQuad),
            Keyframe::new(100.0, 100.0, Ease::OutCubic),
            Keyframe::new(300.0, 200.0, Ease::Linear),
        ])
        .expect("valid track")
    }

    #[test]
    fn samples_multiple_segments_with_independent_easing() {
        let mut animation = track();
        animation.play(0.0);
        assert_eq!(animation.tick(50.0).expect("sample").value, 25.0);
        assert_eq!(animation.tick(200.0).expect("sample").value, 187.5);
    }

    #[test]
    fn rejects_unsorted_or_nonzero_start_times() {
        assert_eq!(
            KeyframeTrack::new(vec![
                Keyframe::new(1.0, 0.0, Ease::Linear),
                Keyframe::new(2.0, 1.0, Ease::Linear),
            ])
            .err(),
            Some(KeyframeError::InvalidKeyframeTime)
        );
        assert_eq!(
            KeyframeTrack::new(vec![
                Keyframe::new(0.0, 0.0, Ease::Linear),
                Keyframe::new(10.0, 1.0, Ease::Linear),
                Keyframe::new(5.0, 2.0, Ease::Linear),
            ])
            .err(),
            Some(KeyframeError::InvalidKeyframeTime)
        );
    }

    #[test]
    fn repeats_and_alternates_direction() {
        let mut animation = track()
            .with_playback(PlaybackConfig {
                repeat_count: 1,
                alternate: true,
            })
            .expect("playback");
        animation.play(0.0);
        let reverse_start = animation.tick(300.0).expect("reverse start");
        assert_eq!(reverse_start.value, 200.0);
        assert!(reverse_start.reversed);
        let end = animation.tick(600.0).expect("finished");
        assert_eq!(end.value, 0.0);
        assert!(end.completed);
        assert_eq!(animation.state(), AnimationState::Completed);
    }

    #[test]
    fn pause_resume_excludes_paused_time() {
        let mut animation = track();
        animation.play(0.0);
        assert_eq!(animation.tick(50.0).expect("first").value, 25.0);
        animation.pause(50.0);
        animation.resume(150.0);
        assert_eq!(animation.tick(200.0).expect("resumed").value, 100.0);
    }

    #[test]
    fn integrates_with_the_shared_scheduler() {
        use katang_scheduler::Scheduler;

        let mut scheduler: Scheduler<KeyframeTrack<f64>> = Scheduler::new();
        let handle = scheduler.add(track()).expect("handle");
        scheduler.play(&handle, 0.0).expect("play");
        let mut value = None;
        assert_eq!(
            scheduler.tick(50.0, |current, frame| {
                if current == &handle {
                    value = Some(frame.value);
                }
            }),
            1
        );
        assert_eq!(value, Some(25.0));
    }

    #[test]
    fn ignores_pause_timestamps_before_playback_starts() {
        let mut animation = track();
        animation.play(100.0);

        // A pause before playback starts must not change the running timeline.
        animation.pause(50.0);

        assert_eq!(animation.state(), AnimationState::Running);
        assert_eq!(animation.tick(150.0).expect("first sample").value, 25.0);
        assert_eq!(animation.tick(200.0).expect("second sample").value, 100.0);
    }

    #[test]
    fn rejects_backwards_timestamps_after_a_sample() {
        let mut animation = track();
        animation.play(0.0);
        assert_eq!(animation.tick(50.0).expect("first").value, 25.0);
        assert!(animation.tick(40.0).is_none());
        assert_eq!(animation.tick(100.0).expect("next").value, 100.0);
    }

    #[test]
    fn implements_animation_driver() {
        let mut animation = track();
        AnimationDriver::play(&mut animation, 10.0);
        let frame = AnimationDriver::tick(&mut animation, 60.0).expect("driver sample");
        assert_eq!(frame.value, 25.0);
    }

    #[test]
    fn cancel_and_reset_restore_idle_lifecycle() {
        let mut animation = track();
        animation.play(0.0);
        animation.cancel();
        assert!(animation.tick(10.0).is_none());
        animation.reset();
        assert_eq!(animation.state(), AnimationState::Idle);
        animation.play(0.0);
        assert_eq!(animation.tick(50.0).expect("replay").value, 25.0);
    }
}

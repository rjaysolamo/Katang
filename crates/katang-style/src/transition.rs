//! Deterministic transitions for animatable component properties.
//!
//! Transitions reuse Katang's shared tween, easing, and interpolation
//! primitives. The host supplies monotonic timestamps; this module owns no
//! clocks, timers, rendering resources, or platform behavior.

use katang_core::{AnimationConfig, AnimationState};
use katang_easing::Ease;
use katang_interpolate::Interpolate;
use katang_tween::{Tween, TweenFrame};

/// Timing and easing selected for a component-property transition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionSpec {
    duration_ms: f64,
    delay_ms: f64,
    ease: Ease,
}

impl TransitionSpec {
    /// Creates a transition specification with no delay.
    ///
    /// Non-finite or negative durations are normalized to zero, matching
    /// Katang's shared animation configuration.
    #[must_use]
    pub fn new(duration_ms: f64, ease: Ease) -> Self {
        Self {
            duration_ms: if duration_ms.is_finite() {
                duration_ms.max(0.0)
            } else {
                0.0
            },
            delay_ms: 0.0,
            ease,
        }
    }

    /// Sets a non-negative finite delay before the transition starts.
    #[must_use]
    pub fn with_delay(mut self, delay_ms: f64) -> Self {
        self.delay_ms = if delay_ms.is_finite() {
            delay_ms.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Returns the transition duration in milliseconds.
    #[must_use]
    pub const fn duration_ms(self) -> f64 {
        self.duration_ms
    }

    /// Returns the delay in milliseconds.
    #[must_use]
    pub const fn delay_ms(self) -> f64 {
        self.delay_ms
    }

    /// Returns the easing curve.
    #[must_use]
    pub const fn ease(self) -> Ease {
        self.ease
    }

    fn animation_config(self) -> AnimationConfig {
        AnimationConfig::new(self.duration_ms).with_delay(self.delay_ms)
    }
}

/// An invalid component transition operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionError {
    /// Retarget timestamps must be finite values; callers supply them monotonically.
    NonFiniteTimestamp,
}

/// A deterministic transition between two typed component-property values.
///
/// Supports every value currently implementing `katang_interpolate::Interpolate`.
/// The caller supplies monotonic timestamps to lifecycle methods and sampling.
#[derive(Debug, Clone, Copy)]
pub struct StyleTransition<T: Interpolate> {
    from: T,
    to: T,
    current: T,
    spec: TransitionSpec,
    tween: Tween<T>,
}

impl<T: Interpolate> StyleTransition<T> {
    /// Creates an idle transition from one typed value to another.
    #[must_use]
    pub fn new(from: T, to: T, spec: TransitionSpec) -> Self {
        Self {
            from,
            to,
            current: from,
            spec,
            tween: Tween::new(from, to, spec.animation_config()).with_ease(spec.ease),
        }
    }

    /// Returns the transition's current animation state.
    #[must_use]
    pub fn state(&self) -> AnimationState {
        self.tween.state()
    }

    /// Returns the configured transition specification.
    #[must_use]
    pub const fn spec(&self) -> TransitionSpec {
        self.spec
    }

    /// Returns the most recently sampled value, or the initial value before sampling.
    #[must_use]
    pub const fn current_value(&self) -> T {
        self.current
    }

    /// Returns the transition's target value.
    #[must_use]
    pub const fn target_value(&self) -> T {
        self.to
    }

    /// Starts the transition at a caller-provided monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) {
        self.tween.play(now_ms);
    }

    /// Pauses the transition while preserving its progress.
    pub fn pause(&mut self, now_ms: f64) {
        self.tween.pause(now_ms);
    }

    /// Resumes a paused transition.
    pub fn resume(&mut self, now_ms: f64) {
        self.tween.resume(now_ms);
    }

    /// Cancels the transition.
    pub fn cancel(&mut self) {
        self.tween.cancel();
    }

    /// Resets the transition to its initial idle state.
    pub fn reset(&mut self) {
        self.tween.reset();
        self.current = self.from;
    }

    /// Retargets from the value sampled at `now_ms` to a new target.
    ///
    /// If the transition is active, it is sampled at the supplied timestamp
    /// before the new tween is created. If it is paused or idle, the most
    /// recently sampled value is used. A non-finite timestamp leaves the
    /// transition unchanged.
    pub fn retarget(
        &mut self,
        to: T,
        now_ms: f64,
        spec: TransitionSpec,
    ) -> Result<(), TransitionError> {
        if !now_ms.is_finite() {
            return Err(TransitionError::NonFiniteTimestamp);
        }

        let _ = self.tick(now_ms);
        let from = self.current;
        self.from = from;
        self.to = to;
        self.spec = spec;
        self.tween = Tween::new(from, to, spec.animation_config()).with_ease(spec.ease);
        self.tween.play(now_ms);
        Ok(())
    }

    /// Samples the transition at a caller-provided monotonic timestamp.
    pub fn tick(&mut self, now_ms: f64) -> Option<TweenFrame<T>> {
        let frame = self.tween.tick(now_ms)?;
        self.current = frame.value;
        Some(frame)
    }

    /// Returns the value from which the current transition began.
    #[must_use]
    pub const fn from(&self) -> T {
        self.from
    }

    /// Returns the transition's target value.
    #[must_use]
    pub const fn to(&self) -> T {
        self.to
    }
}

#[cfg(test)]
mod tests {
    use super::{StyleTransition, TransitionError, TransitionSpec};
    use katang_core::AnimationState;
    use katang_easing::Ease;

    #[test]
    fn samples_a_component_property_with_shared_easing() {
        let mut transition =
            StyleTransition::new(0.0_f64, 100.0, TransitionSpec::new(100.0, Ease::InCubic));
        transition.play(10.0);
        let frame = transition.tick(60.0).expect("active transition");
        assert_eq!(frame.raw_progress, 0.5);
        assert_eq!(frame.value, 12.5);
        assert!(!frame.completed);
        assert_eq!(transition.current_value(), 12.5);
    }

    #[test]
    fn delay_and_completion_follow_shared_tween_semantics() {
        let spec = TransitionSpec::new(100.0, Ease::Linear).with_delay(25.0);
        let mut transition = StyleTransition::new(0.0_f32, 1.0, spec);
        transition.play(0.0);
        assert!(transition.tick(10.0).is_none());
        let frame = transition.tick(125.0).expect("completed transition");
        assert_eq!(frame.value, 1.0);
        assert!(frame.completed);
        assert_eq!(transition.state(), AnimationState::Completed);
    }

    #[test]
    fn pause_and_resume_exclude_paused_time() {
        let mut transition =
            StyleTransition::new(0.0_f64, 10.0, TransitionSpec::new(100.0, Ease::Linear));
        transition.play(0.0);
        assert_eq!(transition.tick(25.0).expect("first sample").value, 2.5);
        transition.pause(25.0);
        transition.resume(75.0);
        assert_eq!(transition.tick(100.0).expect("resumed").value, 5.0);
    }

    #[test]
    fn interruption_retargets_from_the_value_sampled_at_the_interruption_time() {
        let mut transition =
            StyleTransition::new(0.0_f64, 100.0, TransitionSpec::new(100.0, Ease::Linear));
        transition.play(0.0);
        transition.tick(40.0).expect("first leg");

        transition
            .retarget(0.0, 40.0, TransitionSpec::new(80.0, Ease::OutQuad))
            .expect("finite interruption timestamp");
        assert_eq!(transition.from(), 40.0);
        assert_eq!(transition.current_value(), 40.0);
        assert_eq!(transition.target_value(), 0.0);

        let frame = transition.tick(80.0).expect("retargeted leg");
        assert_eq!(frame.value, 10.0);
    }

    #[test]
    fn retarget_samples_the_old_transition_at_the_interruption_timestamp() {
        let mut transition =
            StyleTransition::new(0.0_f64, 100.0, TransitionSpec::new(100.0, Ease::Linear));
        transition.play(0.0);

        transition
            .retarget(0.0, 60.0, TransitionSpec::new(100.0, Ease::Linear))
            .expect("finite interruption timestamp");
        assert_eq!(transition.from(), 60.0);
    }

    #[test]
    fn zero_duration_completes_on_the_first_sample() {
        let mut transition =
            StyleTransition::new(2.0_f64, 8.0, TransitionSpec::new(0.0, Ease::Linear));
        transition.play(5.0);
        let frame = transition.tick(5.0).expect("zero-duration sample");
        assert_eq!(frame.value, 8.0);
        assert!(frame.completed);
    }

    #[test]
    fn invalid_duration_and_delay_are_normalized() {
        let spec = TransitionSpec::new(f64::NAN, Ease::Linear).with_delay(f64::INFINITY);
        assert_eq!(spec.duration_ms(), 0.0);
        assert_eq!(spec.delay_ms(), 0.0);
    }

    #[test]
    fn non_finite_retarget_timestamp_does_not_change_transition() {
        let mut transition =
            StyleTransition::new(0.0_f64, 100.0, TransitionSpec::new(100.0, Ease::Linear));
        transition.play(0.0);
        transition.tick(25.0).expect("sample");

        assert_eq!(
            transition.retarget(0.0, f64::NAN, TransitionSpec::new(50.0, Ease::OutQuad)),
            Err(TransitionError::NonFiniteTimestamp)
        );
        assert_eq!(transition.from(), 0.0);
        assert_eq!(transition.to(), 100.0);
        assert_eq!(transition.current_value(), 25.0);
    }

    #[test]
    fn reset_restores_the_initial_value() {
        let mut transition =
            StyleTransition::new(0.0_f64, 100.0, TransitionSpec::new(100.0, Ease::Linear));
        transition.play(0.0);
        transition.tick(50.0).expect("sample");
        transition.reset();
        assert_eq!(transition.current_value(), 0.0);
        assert_eq!(transition.state(), AnimationState::Idle);
    }
}

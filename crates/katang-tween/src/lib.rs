#![forbid(unsafe_code)]
//! Typed, renderer-independent tween composition for Katang.
//!
//! A tween combines [`katang_core`] lifecycle timing, [`katang_easing`] curve
//! sampling, and [`katang_interpolate`] value interpolation. The host supplies
//! every timestamp; all calls must use the same monotonic millisecond clock.
//!
//! ```
//! use katang_core::AnimationConfig;
//! use katang_easing::Ease;
//! use katang_tween::Tween;
//!
//! let mut tween = Tween::new(0.0_f64, 100.0, AnimationConfig::new(800.0))
//!     .with_ease(Ease::OutCubic);
//! tween.play(0.0);
//! let frame = tween.tick(400.0).expect("active tween");
//! assert_eq!(frame.value, 87.5);
//! assert_eq!(frame.raw_progress, 0.5);
//! assert_eq!(frame.progress, 0.875);
//! ```
//!
//! The default easing is [`Ease::Linear`]. The returned frame exposes both raw
//! and eased progress; overshooting curves may produce values outside the
//! endpoint range. Clamp only at the host/property boundary when required.

use katang_core::{Animation, AnimationConfig, AnimationDriver, AnimationFrame, AnimationState};
use katang_easing::Ease;
use katang_interpolate::Interpolate;

/// A sampled tween value and its normalized progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TweenFrame<T> {
    /// Interpolated value for this frame.
    pub value: T,
    /// Raw, uneased progress in the inclusive unit interval.
    pub raw_progress: f64,
    /// Eased progress used to calculate value.
    pub progress: f64,
    /// Whether this sample completed the tween.
    pub completed: bool,
}

/// A typed tween composed from Katang's lifecycle, easing, and interpolation
/// primitives.
///
/// A tween owns no platform resources. The host application supplies monotonic
/// timestamps to play and tick, making the same tween usable from native Rust,
/// WebAssembly, and mobile bindings.
#[derive(Debug, Clone, Copy)]
pub struct Tween<T: Interpolate> {
    from: T,
    to: T,
    animation: Animation,
    ease: Ease,
}

impl<T: Interpolate> Tween<T> {
    /// Creates an idle tween using an existing core animation configuration.
    #[must_use]
    pub fn new(from: T, to: T, config: AnimationConfig) -> Self {
        Self {
            from,
            to,
            animation: Animation::new(config),
            ease: Ease::Linear,
        }
    }

    /// Selects the easing curve.
    #[must_use]
    pub fn with_ease(mut self, ease: Ease) -> Self {
        self.ease = ease;
        self
    }

    /// Returns the current lifecycle state.
    #[must_use]
    pub fn state(&self) -> AnimationState {
        self.animation.state()
    }

    /// Starts the tween at a caller-provided monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) {
        self.animation.play(now_ms);
    }

    /// Pauses the tween while preserving its progress.
    pub fn pause(&mut self, now_ms: f64) {
        self.animation.pause(now_ms);
    }

    /// Resumes a paused tween.
    pub fn resume(&mut self, now_ms: f64) {
        self.animation.resume(now_ms);
    }

    /// Cancels the tween.
    pub fn cancel(&mut self) {
        self.animation.cancel();
    }

    /// Resets the tween to its initial idle state.
    pub fn reset(&mut self) {
        self.animation.reset();
    }

    /// Advances the tween and returns its interpolated value when a frame exists.
    pub fn tick(&mut self, now_ms: f64) -> Option<TweenFrame<T>> {
        let frame: AnimationFrame = self.animation.tick(now_ms)?;
        let progress = self.ease.sample(frame.progress);
        Some(TweenFrame {
            value: T::interpolate(self.from, self.to, progress),
            raw_progress: frame.progress,
            progress,
            completed: frame.completed,
        })
    }
}

impl<T: Interpolate> AnimationDriver for Tween<T> {
    type Frame = TweenFrame<T>;

    fn state(&self) -> AnimationState {
        Tween::state(self)
    }
    fn play(&mut self, now_ms: f64) {
        Tween::play(self, now_ms);
    }
    fn pause(&mut self, now_ms: f64) {
        Tween::pause(self, now_ms);
    }
    fn resume(&mut self, now_ms: f64) {
        Tween::resume(self, now_ms);
    }
    fn cancel(&mut self) {
        Tween::cancel(self);
    }
    fn reset(&mut self) {
        Tween::reset(self);
    }
    fn tick(&mut self, now_ms: f64) -> Option<Self::Frame> {
        Tween::tick(self, now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::Tween;
    use katang_core::{AnimationConfig, AnimationState};
    use katang_easing::Ease;
    use katang_interpolate::Point2;

    #[test]
    fn interpolates_a_scalar_with_easing() {
        let mut tween =
            Tween::new(0.0_f64, 100.0, AnimationConfig::new(100.0)).with_ease(Ease::InCubic);
        tween.play(0.0);
        let frame = tween.tick(50.0).expect("active tween");
        assert_eq!(frame.raw_progress, 0.5);
        assert_eq!(frame.progress, 0.125);
        assert_eq!(frame.value, 12.5);
        assert!(!frame.completed);
    }

    #[test]
    fn interpolates_typed_points() {
        let mut tween = Tween::new(
            Point2 { x: 0.0, y: 10.0 },
            Point2 { x: 10.0, y: 30.0 },
            AnimationConfig::new(100.0),
        );
        tween.play(0.0);
        let frame = tween.tick(50.0).expect("active tween");
        assert_eq!(frame.value, Point2 { x: 5.0, y: 20.0 });
    }

    #[test]
    fn preserves_core_delay_and_completion_semantics() {
        let mut tween = Tween::new(0.0_f32, 1.0, AnimationConfig::new(100.0).with_delay(25.0));
        tween.play(0.0);
        assert!(tween.tick(10.0).is_none());
        let frame = tween.tick(125.0).expect("completed tween");
        assert_eq!(frame.value, 1.0);
        assert!(frame.completed);
        assert_eq!(tween.state(), AnimationState::Completed);
    }

    #[test]
    fn pause_resume_uses_the_core_clock() {
        let mut tween = Tween::new(0.0_f64, 10.0, AnimationConfig::new(100.0));
        tween.play(0.0);
        tween.pause(25.0);
        tween.resume(75.0);
        let frame = tween.tick(100.0).expect("resumed tween");
        assert_eq!(frame.value, 5.0);
    }

    #[test]
    fn cancel_stops_sampling() {
        let mut tween = Tween::new(0.0_f64, 10.0, AnimationConfig::new(100.0));
        tween.play(0.0);
        tween.cancel();
        assert!(tween.tick(50.0).is_none());
        assert_eq!(tween.state(), AnimationState::Cancelled);
    }
}

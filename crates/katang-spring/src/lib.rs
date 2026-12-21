#![forbid(unsafe_code)]
//! Deterministic, renderer-independent damped spring physics.
//!
//! A spring solves the damped oscillator analytically for under-, critical-,
//! and over-damped configurations. The closed-form solution makes samples
//! independent of frame rate; it does not numerically integrate per-frame
//! forces. The host supplies monotonic timestamps in milliseconds.
//!
//! `SpringConfig` requires positive finite mass and stiffness and
//! non-negative finite damping. Rest thresholds are expressed in value-units
//! per second and value units respectively. Built-in values support `f64`,
//! `f32`, and `Point2`; custom types can implement `SpringValue`.
//!
//! Changing a running spring's target first advances it to the supplied
//! timestamp, then preserves its current position and velocity. A backwards
//! or non-finite timestamp is rejected by `set_target`; invalid samples are
//! not emitted by `tick`.
//!
//! # Example
//!
//! ```
//! use katang_spring::{Spring, SpringConfig, SpringError};
//!
//! # fn main() -> Result<(), SpringError> {
//! let mut spring = Spring::new(0.0_f64, 1.0, SpringConfig::default())?;
//! spring.play(1_000.0);
//! let Some(frame) = spring.tick(1_016.0) else {
//!     return Err(SpringError::InvalidTimestamp);
//! };
//! assert!(frame.value.is_finite());
//! assert!(frame.velocity.is_finite());
//! # Ok(())
//! # }
//! ```
use katang_core::{AnimationDriver, AnimationState};
use katang_interpolate::Point2;

/// Arithmetic required for values moved by a spring.
pub trait SpringValue: Copy {
    /// Adds two values.
    fn add(self, other: Self) -> Self;
    /// Subtracts another value.
    fn sub(self, other: Self) -> Self;
    /// Multiplies a value by a scalar.
    fn scale(self, factor: f64) -> Self;
    /// Returns the Euclidean magnitude.
    fn magnitude(self) -> f64;
    /// Checks that every component is finite.
    fn is_finite(self) -> bool;
}

impl SpringValue for f64 {
    fn add(self, other: Self) -> Self {
        self + other
    }
    fn sub(self, other: Self) -> Self {
        self - other
    }
    fn scale(self, factor: f64) -> Self {
        self * factor
    }
    fn magnitude(self) -> f64 {
        self.abs()
    }
    fn is_finite(self) -> bool {
        self.is_finite()
    }
}

impl SpringValue for f32 {
    fn add(self, other: Self) -> Self {
        (f64::from(self) + f64::from(other)) as Self
    }
    fn sub(self, other: Self) -> Self {
        (f64::from(self) - f64::from(other)) as Self
    }
    fn scale(self, factor: f64) -> Self {
        (f64::from(self) * factor) as Self
    }
    fn magnitude(self) -> f64 {
        f64::from(self).abs()
    }
    fn is_finite(self) -> bool {
        self.is_finite()
    }
}

impl SpringValue for Point2 {
    fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }
    fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }
    fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
        }
    }
    fn magnitude(self) -> f64 {
        self.x.hypot(self.y)
    }
    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Errors returned by spring configuration and value validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpringError {
    /// Mass and stiffness must be positive; damping must be non-negative.
    InvalidConfig,
    /// A position, target, velocity, or threshold was not finite.
    NonFiniteValue,
    /// A timestamp was non-finite or moved backwards.
    InvalidTimestamp,
    /// Spring arithmetic produced a non-finite intermediate or sample.
    NumericalOverflow,
}

/// Physical parameters for a damped spring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringConfig {
    mass: f64,
    stiffness: f64,
    damping: f64,
    rest_speed: f64,
    rest_delta: f64,
}

impl SpringConfig {
    /// Creates a configuration using mass, stiffness, and damping coefficients.
    pub fn new(mass: f64, stiffness: f64, damping: f64) -> Result<Self, SpringError> {
        if !mass.is_finite()
            || mass <= 0.0
            || !stiffness.is_finite()
            || stiffness <= 0.0
            || !damping.is_finite()
            || damping < 0.0
        {
            return Err(SpringError::InvalidConfig);
        }
        let omega = (stiffness / mass).sqrt();
        let damping_ratio = (damping / mass) / (2.0 * omega);
        if !omega.is_finite()
            || !damping_ratio.is_finite()
            || damping_ratio > f64::MAX.sqrt()
        {
            return Err(SpringError::InvalidConfig);
        }
        Ok(Self {
            mass,
            stiffness,
            damping,
            rest_speed: 0.01,
            rest_delta: 0.01,
        })
    }

    /// Sets the velocity and distance thresholds used to settle the spring.
    pub fn with_rest_thresholds(
        mut self,
        rest_speed: f64,
        rest_delta: f64,
    ) -> Result<Self, SpringError> {
        if !rest_speed.is_finite()
            || rest_speed < 0.0
            || !rest_delta.is_finite()
            || rest_delta < 0.0
        {
            return Err(SpringError::InvalidConfig);
        }
        self.rest_speed = rest_speed;
        self.rest_delta = rest_delta;
        Ok(self)
    }

    /// Returns the mass.
    #[must_use]
    pub fn mass(self) -> f64 {
        self.mass
    }
    /// Returns the stiffness coefficient.
    #[must_use]
    pub fn stiffness(self) -> f64 {
        self.stiffness
    }
    /// Returns the damping coefficient.
    #[must_use]
    pub fn damping(self) -> f64 {
        self.damping
    }
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self {
            mass: 1.0,
            stiffness: 170.0,
            damping: 26.0,
            rest_speed: 0.01,
            rest_delta: 0.01,
        }
    }
}

/// A sampled spring position and velocity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringFrame<T> {
    /// Current position.
    pub value: T,
    /// Current velocity in value units per second.
    pub velocity: T,
    /// Whether the spring has settled at its target.
    pub settled: bool,
}

/// A damped spring solved analytically for under-, critical-, and over-damping.
///
/// The host supplies monotonic timestamps in milliseconds. The closed-form
/// solution avoids numerical integration drift and is independent of frame rate.
#[derive(Debug, Clone, Copy)]
pub struct Spring<T: SpringValue> {
    initial: T,
    initial_target: T,
    target: T,
    position: T,
    velocity: T,
    config: SpringConfig,
    state: AnimationState,
    last_tick_ms: Option<f64>,
}

impl<T: SpringValue> Spring<T> {
    /// Creates a spring at the initial position that moves toward the target.
    pub fn new(initial: T, target: T, config: SpringConfig) -> Result<Self, SpringError> {
        if !initial.is_finite() || !target.is_finite() {
            return Err(SpringError::NonFiniteValue);
        }
        Ok(Self {
            initial,
            initial_target: target,
            target,
            position: initial,
            velocity: initial.scale(0.0),
            config,
            state: AnimationState::Idle,
            last_tick_ms: None,
        })
    }

    /// Returns the lifecycle state.
    #[must_use]
    pub fn state(&self) -> AnimationState {
        self.state
    }
    /// Returns the current position.
    #[must_use]
    pub fn value(&self) -> T {
        self.position
    }
    /// Returns the current velocity.
    #[must_use]
    pub fn velocity(&self) -> T {
        self.velocity
    }
    /// Returns the current target.
    #[must_use]
    pub fn target(&self) -> T {
        self.target
    }

    /// Sets velocity before playback.
    pub fn set_initial_velocity(&mut self, velocity: T) -> Result<(), SpringError> {
        if !velocity.is_finite() {
            return Err(SpringError::NonFiniteValue);
        }
        self.velocity = velocity;
        Ok(())
    }

    /// Changes the target while preserving current position and velocity.
    pub fn set_target(&mut self, target: T, now_ms: f64) -> Result<(), SpringError> {
        if !target.is_finite() {
            return Err(SpringError::NonFiniteValue);
        }
        if self.state == AnimationState::Running {
            let Some(previous_ms) = self.last_tick_ms else {
                return Err(SpringError::InvalidTimestamp);
            };
            if !now_ms.is_finite() || now_ms < previous_ms {
                return Err(SpringError::InvalidTimestamp);
            }
            if !self.advance(now_ms)? {
                return Err(SpringError::InvalidTimestamp);
            }
        }
        self.target = target;
        if self.state == AnimationState::Completed {
            if !now_ms.is_finite() {
                return Err(SpringError::InvalidTimestamp);
            }
            self.state = AnimationState::Running;
            self.last_tick_ms = Some(now_ms);
        } else if self.state == AnimationState::Running {
            self.last_tick_ms = Some(now_ms);
        }
        Ok(())
    }

    /// Starts or resumes clock progression without resetting position.
    pub fn play(&mut self, now_ms: f64) {
        if now_ms.is_finite() && self.state != AnimationState::Running {
            self.last_tick_ms = Some(now_ms);
            self.state = AnimationState::Running;
        }
    }

    /// Samples and pauses the spring.
    pub fn pause(&mut self, now_ms: f64) {
        if self.state != AnimationState::Running
            || !matches!(self.advance(now_ms), Ok(true))
        {
            return;
        }
        if self.state != AnimationState::Running {
            return;
        }
        self.state = AnimationState::Paused;
        self.last_tick_ms = None;
    }

    /// Resumes a paused spring from a monotonic timestamp.
    pub fn resume(&mut self, now_ms: f64) {
        if self.state == AnimationState::Paused && now_ms.is_finite() {
            self.last_tick_ms = Some(now_ms);
            self.state = AnimationState::Running;
        }
    }

    /// Cancels the spring.
    pub fn cancel(&mut self) {
        self.state = AnimationState::Cancelled;
        self.last_tick_ms = None;
    }

    /// Resets position, velocity, and lifecycle.
    pub fn reset(&mut self) {
        self.position = self.initial;
        self.target = self.initial_target;
        self.velocity = self.initial.scale(0.0);
        self.state = AnimationState::Idle;
        self.last_tick_ms = None;
    }

    /// Advances the spring and returns its current sample.
    ///
    /// Returns `None` for an invalid or backwards timestamp, or when numerical
    /// overflow prevents a finite sample. On overflow, the previous state is
    /// preserved so the host may retry with a smaller time step.
    pub fn tick(&mut self, now_ms: f64) -> Option<SpringFrame<T>> {
        if !matches!(self.advance(now_ms), Ok(true)) {
            return None;
        }
        Some(SpringFrame {
            value: self.position,
            velocity: self.velocity,
            settled: self.state == AnimationState::Completed,
        })
    }

    fn advance(&mut self, now_ms: f64) -> Result<bool, SpringError> {
        if self.state != AnimationState::Running || !now_ms.is_finite() {
            return Ok(false);
        }
        let Some(previous_ms) = self.last_tick_ms else {
            return Err(SpringError::InvalidTimestamp);
        };
        if now_ms < previous_ms {
            return Ok(false);
        }
        let dt = (now_ms - previous_ms) / 1000.0;
        if !dt.is_finite() {
            return Err(SpringError::NumericalOverflow);
        }
        if dt == 0.0 {
            return Ok(true);
        }

        let displacement = self.position.sub(self.target);
        let omega = (self.config.stiffness / self.config.mass).sqrt();
        let zeta = (self.config.damping / self.config.mass) / (2.0 * omega);
        let (next_displacement, next_velocity) =
            solve_damped(displacement, self.velocity, omega, zeta, dt);
        let next_position = self.target.add(next_displacement);
        if !next_displacement.is_finite()
            || !next_velocity.is_finite()
            || !next_position.is_finite()
        {
            return Err(SpringError::NumericalOverflow);
        }

        let remaining = next_position.sub(self.target).magnitude();
        let speed = next_velocity.magnitude();
        if !remaining.is_finite() || !speed.is_finite() {
            return Err(SpringError::NumericalOverflow);
        }

        // Commit state only after every computed component has been validated.
        self.last_tick_ms = Some(now_ms);
        self.position = next_position;
        self.velocity = next_velocity;

        if remaining <= self.config.rest_delta && speed <= self.config.rest_speed {
            self.position = self.target;
            self.velocity = self.velocity.scale(0.0);
            self.state = AnimationState::Completed;
            self.last_tick_ms = None;
        }
        Ok(true)
    }
}

impl<T: SpringValue> AnimationDriver for Spring<T> {
    type Frame = SpringFrame<T>;
    fn state(&self) -> AnimationState {
        Spring::state(self)
    }
    fn play(&mut self, now_ms: f64) {
        Spring::play(self, now_ms);
    }
    fn pause(&mut self, now_ms: f64) {
        Spring::pause(self, now_ms);
    }
    fn resume(&mut self, now_ms: f64) {
        Spring::resume(self, now_ms);
    }
    fn cancel(&mut self) {
        Spring::cancel(self);
    }
    fn reset(&mut self) {
        Spring::reset(self);
    }
    fn tick(&mut self, now_ms: f64) -> Option<Self::Frame> {
        Spring::tick(self, now_ms)
    }
}

fn solve_damped<T: SpringValue>(x: T, v: T, omega: f64, zeta: f64, dt: f64) -> (T, T) {
    if zeta < 1.0 - 1.0e-6 {
        let decay = zeta * omega;
        let damped = omega * (1.0 - zeta * zeta).sqrt();
        let a = x;
        let b = v.add(x.scale(decay)).scale(1.0 / damped);
        let angle = damped * dt;
        let (sin, cos) = angle.sin_cos();
        let envelope = (-decay * dt).exp();
        let position = a.scale(cos).add(b.scale(sin)).scale(envelope);
        let velocity = a
            .scale(-decay * cos - damped * sin)
            .add(b.scale(-decay * sin + damped * cos))
            .scale(envelope);
        (position, velocity)
    } else if zeta <= 1.0 + 1.0e-6 {
        let b = v.add(x.scale(omega));
        let envelope = (-omega * dt).exp();
        (
            x.add(b.scale(dt)).scale(envelope),
            v.sub(b.scale(omega * dt)).scale(envelope),
        )
    } else {
        let root = (zeta * zeta - 1.0).sqrt();
        let r1 = -omega * (zeta - root);
        let r2 = -omega * (zeta + root);
        let c1 = v.sub(x.scale(r2)).scale(1.0 / (r1 - r2));
        let c2 = x.sub(c1);
        let e1 = (r1 * dt).exp();
        let e2 = (r2 * dt).exp();
        (
            c1.scale(e1).add(c2.scale(e2)),
            c1.scale(r1 * e1).add(c2.scale(r2 * e2)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Spring, SpringConfig, SpringError};
    use katang_core::AnimationState;
    use katang_interpolate::Point2;

    fn config(damping: f64) -> SpringConfig {
        SpringConfig::new(1.0, 100.0, damping).expect("valid config")
    }

    #[test]
    fn rejects_damping_ratio_that_overflows_the_closed_form_solver() {
        assert_eq!(
            SpringConfig::new(1.0, 1.0, 1.0e200),
            Err(SpringError::InvalidConfig)
        );
    }

    #[test]
    fn numerical_overflow_does_not_mutate_running_spring_state() {
        let mut spring =
            Spring::new(f64::MAX, -f64::MAX, config(20.0)).expect("finite endpoints");
        spring.play(0.0);

        assert_eq!(spring.tick(100.0), None);
        assert_eq!(spring.value(), f64::MAX);
        assert_eq!(spring.velocity(), 0.0);
        assert_eq!(spring.state(), AnimationState::Running);
    }

    #[test]
    fn retargeting_propagates_numerical_overflow_without_mutation() {
        let mut spring =
            Spring::new(f64::MAX, -f64::MAX, config(20.0)).expect("finite endpoints");
        spring.play(0.0);

        assert_eq!(
            spring.set_target(0.0, 100.0),
            Err(SpringError::NumericalOverflow)
        );
        assert_eq!(spring.target(), -f64::MAX);
        assert_eq!(spring.value(), f64::MAX);
        assert_eq!(spring.velocity(), 0.0);
        assert_eq!(spring.state(), AnimationState::Running);
    }

    #[test]
    fn validates_parameters_and_values() {
        assert_eq!(
            SpringConfig::new(0.0, 100.0, 10.0),
            Err(SpringError::InvalidConfig)
        );
        assert_eq!(
            SpringConfig::new(1.0, 0.0, 10.0),
            Err(SpringError::InvalidConfig)
        );
        assert_eq!(
            SpringConfig::new(1.0, 100.0, -1.0),
            Err(SpringError::InvalidConfig)
        );
        assert!(matches!(
            Spring::new(f64::NAN, 1.0, config(10.0)),
            Err(SpringError::NonFiniteValue)
        ));
    }

    #[test]
    fn underdamped_spring_overshoots_and_settles() {
        let mut spring = Spring::new(0.0_f64, 1.0, config(4.0)).expect("spring");
        spring.play(0.0);
        assert!(spring.tick(500.0).expect("sample").value > 1.0);
        assert!(spring.tick(10_000.0).expect("settled").settled);
        assert_eq!(spring.value(), 1.0);
    }

    #[test]
    fn critically_damped_spring_approaches_without_overshoot() {
        let mut spring = Spring::new(0.0_f64, 1.0, config(20.0)).expect("spring");
        spring.play(0.0);
        let value = spring.tick(500.0).expect("sample").value;
        assert!(value > 0.0 && value < 1.0);
    }

    #[test]
    fn overdamped_spring_approaches_target() {
        let mut spring = Spring::new(0.0_f64, 1.0, config(40.0)).expect("spring");
        spring.play(0.0);
        let value = spring.tick(500.0).expect("sample").value;
        assert!(value > 0.0 && value < 1.0);
    }

    #[test]
    fn analytical_solution_is_independent_of_frame_rate() {
        let mut one_step = Spring::new(0.0_f64, 1.0, config(8.0)).expect("spring");
        let mut many_steps = one_step;
        one_step.play(0.0);
        many_steps.play(0.0);
        let expected = one_step.tick(500.0).expect("sample").value;
        for time in (1..=500).step_by(10) {
            many_steps.tick(f64::from(time));
        }
        let actual = many_steps.tick(500.0).expect("sample").value;
        assert!((expected - actual).abs() < 1.0e-10);
    }

    #[test]
    fn retargeting_preserves_velocity() {
        let mut spring = Spring::new(0.0_f64, 1.0, config(8.0)).expect("spring");
        spring.play(0.0);
        spring.tick(100.0);
        let velocity = spring.velocity();
        spring.set_target(-1.0, 100.0).expect("retarget");
        assert_eq!(spring.velocity(), velocity);
        assert_eq!(spring.target(), -1.0);
    }

    #[test]
    fn pause_resume_excludes_paused_time() {
        let mut spring = Spring::new(0.0_f64, 1.0, config(12.0)).expect("spring");
        spring.play(0.0);
        spring.pause(100.0);
        let paused = spring.value();
        spring.resume(10_000.0);
        spring.tick(10_100.0);
        let mut reference = Spring::new(0.0_f64, 1.0, config(12.0)).expect("spring");
        reference.play(0.0);
        reference.tick(200.0);
        assert!((spring.value() - reference.value()).abs() < 1.0e-10);
        assert!(paused > 0.0);
    }

    #[test]
    fn supports_two_dimensional_values() {
        let mut spring = Spring::new(
            Point2 { x: 0.0, y: 0.0 },
            Point2 { x: 10.0, y: 20.0 },
            config(12.0),
        )
        .expect("spring");
        spring.play(0.0);
        let frame = spring.tick(100.0).expect("sample");
        assert!(frame.value.x > 0.0 && frame.value.y > 0.0);
    }

    #[test]
    fn integrates_with_the_m2_scheduler() {
        use katang_scheduler::Scheduler;

        let spring = Spring::new(0.0_f64, 1.0, config(20.0)).expect("spring");
        let mut scheduler: Scheduler<Spring<f64>> = Scheduler::new();
        let handle = scheduler.add(spring).expect("handle");
        scheduler.play(&handle, 0.0).expect("play");
        let mut sampled = false;
        assert_eq!(
            scheduler.tick(100.0, |current, frame| {
                if current == &handle {
                    sampled = frame.value > 0.0;
                }
            }),
            1
        );
        assert!(sampled);
    }

    #[test]
    fn reset_restores_the_original_target_after_retargeting() {
        let mut spring = Spring::new(0.0_f64, 10.0, config(20.0)).expect("spring");
        spring.set_target(20.0, 0.0).expect("retarget while idle");
        spring.reset();
        assert_eq!(spring.value(), 0.0);
        assert_eq!(spring.target(), 10.0);
        assert_eq!(spring.velocity(), 0.0);
    }

    #[test]
    fn implements_scheduler_lifecycle() {
        let mut spring = Spring::new(0.0_f64, 1.0, config(20.0)).expect("spring");
        spring.play(0.0);
        assert!(spring.tick(10_000.0).expect("settled").settled);
        spring.reset();
        spring.play(20_000.0);
        assert!(spring.tick(20_100.0).is_some());
        assert_eq!(spring.state(), AnimationState::Running);
    }
}

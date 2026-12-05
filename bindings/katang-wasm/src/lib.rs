#![forbid(unsafe_code)]
//! JavaScript-facing bindings for Katang's deterministic animation engine.
//!
//! The host supplies monotonic timestamps. This crate does not access browser
//! clocks, schedule frames, or manipulate DOM elements.

use katang_core::{Animation, AnimationConfig, AnimationState};
use katang_easing::Ease;
use katang_tween::Tween;
use wasm_bindgen::prelude::*;

const INVALID_NUMBER: &str = "animation values and timestamps must be finite";

/// A basic animation clock retained for low-level timing use.
#[wasm_bindgen]
pub struct WasmAnimation {
    inner: Animation,
}

#[wasm_bindgen]
impl WasmAnimation {
    /// Creates an animation with a finite, non-negative duration in milliseconds.
    #[wasm_bindgen(constructor)]
    pub fn new(duration_ms: f64) -> Result<WasmAnimation, JsValue> {
        validate_non_negative(duration_ms, "duration_ms")?;
        Ok(Self {
            inner: Animation::new(AnimationConfig::new(duration_ms)),
        })
    }

    /// Starts the animation at a caller-provided monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) -> Result<(), JsValue> {
        validate_finite(now_ms, "now_ms")?;
        self.inner.play(now_ms);
        Ok(())
    }

    /// Advances the animation and returns normalized progress when a frame exists.
    pub fn tick(&mut self, now_ms: f64) -> Result<f64, JsValue> {
        validate_finite(now_ms, "now_ms")?;
        Ok(self
            .inner
            .tick(now_ms)
            .map_or(f64::NAN, |frame| frame.progress))
    }

    /// Pauses the animation at a monotonic timestamp.
    pub fn pause(&mut self, now_ms: f64) -> Result<(), JsValue> {
        validate_finite(now_ms, "now_ms")?;
        self.inner.pause(now_ms);
        Ok(())
    }

    /// Resumes the animation at a monotonic timestamp.
    pub fn resume(&mut self, now_ms: f64) -> Result<(), JsValue> {
        validate_finite(now_ms, "now_ms")?;
        self.inner.resume(now_ms);
        Ok(())
    }

    /// Cancels the animation.
    pub fn cancel(&mut self) {
        self.inner.cancel();
    }

    /// Resets the animation to its idle state.
    pub fn reset(&mut self) {
        self.inner.reset();
    }

    /// Returns the lifecycle state as a stable lowercase string.
    pub fn state(&self) -> String {
        state_name(self.inner.state()).to_owned()
    }
}

/// A scalar tween exposed to JavaScript with Katang's native easing and interpolation.
#[wasm_bindgen]
pub struct WasmTween {
    inner: Tween<f64>,
}

#[wasm_bindgen]
impl WasmTween {
    /// Creates a scalar tween. Durations must be finite and non-negative.
    /// Easing names use kebab-case, such as "out-cubic".
    #[wasm_bindgen(constructor)]
    pub fn new(
        from: f64,
        to: f64,
        duration_ms: f64,
        delay_ms: f64,
        easing: &str,
    ) -> Result<WasmTween, JsValue> {
        validate_finite(from, "from")?;
        validate_finite(to, "to")?;
        validate_non_negative(duration_ms, "duration_ms")?;
        validate_non_negative(delay_ms, "delay_ms")?;
        let ease =
            parse_ease(easing).ok_or_else(|| JsValue::from_str("unsupported easing name"))?;
        let config = AnimationConfig::new(duration_ms).with_delay(delay_ms);
        Ok(Self {
            inner: Tween::new(from, to, config).with_ease(ease),
        })
    }

    /// Starts or restarts this tween at a caller-provided monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) -> Result<(), JsValue> {
        validate_finite(now_ms, "now_ms")?;
        self.inner.play(now_ms);
        Ok(())
    }

    /// Pauses the tween at a monotonic timestamp.
    pub fn pause(&mut self, now_ms: f64) -> Result<(), JsValue> {
        validate_finite(now_ms, "now_ms")?;
        self.inner.pause(now_ms);
        Ok(())
    }

    /// Resumes the tween at a monotonic timestamp.
    pub fn resume(&mut self, now_ms: f64) -> Result<(), JsValue> {
        validate_finite(now_ms, "now_ms")?;
        self.inner.resume(now_ms);
        Ok(())
    }

    /// Samples the interpolated scalar value, or returns None if no frame exists.
    pub fn tick(&mut self, now_ms: f64) -> Result<f64, JsValue> {
        validate_finite(now_ms, "now_ms")?;
        Ok(self
            .inner
            .tick(now_ms)
            .map_or(f64::NAN, |frame| frame.value))
    }

    /// Cancels the tween.
    pub fn cancel(&mut self) {
        self.inner.cancel();
    }

    /// Resets the tween to its idle state.
    pub fn reset(&mut self) {
        self.inner.reset();
    }

    /// Returns the lifecycle state as a stable lowercase string.
    pub fn state(&self) -> String {
        state_name(self.inner.state()).to_owned()
    }
}

fn validate_finite(value: f64, name: &str) -> Result<(), JsValue> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(JsValue::from_str(&format!(
            "{name} must be finite; {INVALID_NUMBER}"
        )))
    }
}

fn validate_non_negative(value: f64, name: &str) -> Result<(), JsValue> {
    validate_finite(value, name)?;
    if value >= 0.0 {
        Ok(())
    } else {
        Err(JsValue::from_str(&format!("{name} must be non-negative")))
    }
}

fn state_name(state: AnimationState) -> &'static str {
    match state {
        AnimationState::Idle => "idle",
        AnimationState::Scheduled => "scheduled",
        AnimationState::Running => "running",
        AnimationState::Paused => "paused",
        AnimationState::Completed => "completed",
        AnimationState::Cancelled => "cancelled",
    }
}

fn parse_ease(name: &str) -> Option<Ease> {
    let ease = match name {
        "linear" => Ease::Linear,
        "in-quad" => Ease::InQuad,
        "out-quad" => Ease::OutQuad,
        "in-out-quad" => Ease::InOutQuad,
        "in-cubic" => Ease::InCubic,
        "out-cubic" => Ease::OutCubic,
        "in-out-cubic" => Ease::InOutCubic,
        "in-quart" => Ease::InQuart,
        "out-quart" => Ease::OutQuart,
        "in-out-quart" => Ease::InOutQuart,
        "out-sine" => Ease::OutSine,
        "in-out-sine" => Ease::InOutSine,
        "in-back" => Ease::InBack,
        "out-back" => Ease::OutBack,
        "in-out-back" => Ease::InOutBack,
        "out-expo" => Ease::OutExpo,
        "out-elastic" => Ease::OutElastic,
        "out-bounce" => Ease::OutBounce,
        _ => return None,
    };
    Some(ease)
}

#[cfg(test)]
mod tests {
    use super::{parse_ease, state_name};
    use katang_core::AnimationState;
    use katang_easing::Ease;

    #[test]
    fn maps_public_easing_names() {
        assert_eq!(parse_ease("linear"), Some(Ease::Linear));
        assert_eq!(parse_ease("in-out-cubic"), Some(Ease::InOutCubic));
        assert_eq!(parse_ease("out-bounce"), Some(Ease::OutBounce));
        assert_eq!(parse_ease("unknown"), None);
    }

    #[test]
    fn exposes_stable_lifecycle_names() {
        assert_eq!(state_name(AnimationState::Idle), "idle");
        assert_eq!(state_name(AnimationState::Completed), "completed");
        assert_eq!(state_name(AnimationState::Cancelled), "cancelled");
    }
}

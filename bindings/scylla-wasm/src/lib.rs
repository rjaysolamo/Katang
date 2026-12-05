#![forbid(unsafe_code)]
//! Minimal WASM-facing surface. Browser scheduling and DOM batching are future work.

use scylla_core::{Animation, AnimationConfig};
use wasm_bindgen::prelude::*;

/// A small WASM-exported animation clock for validating the binding pipeline.
#[wasm_bindgen]
pub struct WasmAnimation {
    inner: Animation,
}

#[wasm_bindgen]
impl WasmAnimation {
    /// Creates an animation with a duration in milliseconds.
    #[wasm_bindgen(constructor)]
    pub fn new(duration_ms: f64) -> Self {
        Self {
            inner: Animation::new(AnimationConfig::new(duration_ms)),
        }
    }

    /// Starts the animation at a caller-provided monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) {
        self.inner.play(now_ms);
    }

    /// Advances the animation and returns normalized progress.
    ///
    /// Returns `-1.0` when no frame is available.
    pub fn tick(&mut self, now_ms: f64) -> f64 {
        self.inner
            .tick(now_ms)
            .map_or(-1.0, |frame| frame.progress)
    }

    /// Cancels the animation.
    pub fn cancel(&mut self) {
        self.inner.cancel();
    }
}

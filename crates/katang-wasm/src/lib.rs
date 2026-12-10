#![forbid(unsafe_code)]
//! Browser-host frame boundary for the Katang runtime.
//!
//! The browser owns `requestAnimationFrame` and its monotonic timestamp.
//! This crate converts that timestamp and forwards it to the shared runtime;
//! it does not create a clock of its own.

/// Browser canvas host integration, available only on `wasm32`.
///
/// Owns the browser canvas binding while delegating frame timing to the host.
#[cfg(target_arch = "wasm32")]
pub mod browser_canvas;

/// Browser animation-frame and document lifecycle adapter, available only on `wasm32`.
#[cfg(target_arch = "wasm32")]
pub mod browser_host;

/// Browser canvas attachment and renderability state.
///
/// This platform-neutral state model does not access the DOM.
pub mod browser_surface;

/// Typed Canvas 2D commands and color conversion values.
///
/// The host translates these commands to its browser canvas context.
pub mod canvas2d;

/// Browser canvas host adapter for WebAssembly targets.
#[cfg(target_arch = "wasm32")]
pub use browser_canvas::BrowserCanvasHost;

/// Browser animation-frame runtime adapter for WebAssembly targets.
#[cfg(target_arch = "wasm32")]
pub use browser_host::BrowserHost;

/// Platform-neutral browser canvas lifecycle state and errors.
pub use browser_surface::{BrowserCanvasSurface, BrowserSurfaceError, BrowserSurfaceState};

/// Canvas 2D command data and validation errors.
pub use canvas2d::{Canvas2DColor, Canvas2DCommand, Canvas2DError, Canvas2DFrame};

use katang_render::FrameTimestamp;
use katang_runtime::{FrameCallback, NativeRuntime, RuntimeError, RuntimeState};

/// Errors returned while forwarding a browser animation-frame timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserFrameError {
    /// The browser timestamp was negative, non-finite, or outside nanosecond range.
    InvalidTimestamp,
    /// The timestamp moved backwards relative to the previous accepted frame.
    Runtime(RuntimeError),
    /// The browser canvas is detached, suspended, or has zero dimensions.
    SurfaceNotRenderable,
}

impl std::fmt::Display for BrowserFrameError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidTimestamp => {
                formatter.write_str("browser frame timestamp must be finite and non-negative")
            }
            Self::Runtime(error) => std::fmt::Display::fmt(error, formatter),
            Self::SurfaceNotRenderable => {
                formatter.write_str("browser canvas surface is not renderable")
            }
        }
    }
}

impl std::error::Error for BrowserFrameError {}

impl From<RuntimeError> for BrowserFrameError {
    fn from(error: RuntimeError) -> Self {
        Self::Runtime(error)
    }
}

/// Adapts browser-provided animation-frame timestamps to the shared runtime.
///
/// The host must pass the `DOMHighResTimeStamp` value supplied by
/// `requestAnimationFrame` without substituting wall-clock time. The value is
/// expressed in milliseconds and converted to the runtime's nanosecond unit.
#[derive(Debug, Clone)]
pub struct BrowserRuntime<C> {
    runtime: NativeRuntime<C>,
}

impl<C> BrowserRuntime<C>
where
    C: FrameCallback,
{
    /// Creates an idle browser runtime around a shared frame callback.
    #[must_use]
    pub const fn new(callback: C) -> Self {
        Self {
            runtime: NativeRuntime::new(callback),
        }
    }

    /// Returns the current lifecycle state.
    #[must_use]
    pub const fn state(&self) -> RuntimeState {
        self.runtime.state()
    }

    /// Returns whether the host should request another animation frame.
    #[must_use]
    pub const fn frame_requested(&self) -> bool {
        self.runtime.frame_requested()
    }

    /// Returns an immutable reference to the wrapped callback.
    #[must_use]
    pub const fn callback(&self) -> &C {
        self.runtime.callback()
    }

    /// Returns a mutable reference to the wrapped callback.
    pub fn callback_mut(&mut self) -> &mut C {
        self.runtime.callback_mut()
    }

    /// Starts the runtime and signals that the host should request a frame.
    pub fn start(&mut self) {
        self.runtime.start();
    }

    /// Suspends frame delivery, for example when the document is hidden.
    pub fn suspend(&mut self) {
        self.runtime.suspend();
    }

    /// Resumes frame delivery and requests a fresh frame.
    pub fn resume(&mut self) {
        self.runtime.resume();
    }

    /// Requests another frame after the host adds new animation work.
    pub fn request_frame(&mut self) {
        self.runtime.request_frame();
    }

    /// Permanently stops frame delivery.
    pub fn stop(&mut self) {
        self.runtime.stop();
    }

    /// Forwards a browser animation-frame timestamp in milliseconds.
    ///
    /// Returns whether the host should schedule another animation frame.
    /// Invalid timestamps are rejected before the shared runtime is called.
    pub fn on_animation_frame(&mut self, timestamp_ms: f64) -> Result<bool, BrowserFrameError> {
        let timestamp_nanos = timestamp_ms * 1_000_000.0;
        if !timestamp_nanos.is_finite()
            || timestamp_nanos < 0.0
            || timestamp_nanos >= u64::MAX as f64
        {
            return Err(BrowserFrameError::InvalidTimestamp);
        }

        let timestamp = FrameTimestamp::from_nanos(timestamp_nanos.round() as u64);
        self.runtime.on_frame(timestamp).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::{BrowserFrameError, BrowserRuntime};
    use katang_render::FrameTimestamp;
    use katang_runtime::{FrameCallback, FrameStep, RuntimeError, RuntimeState};

    #[derive(Debug, Default)]
    struct Recorder {
        steps: Vec<FrameStep>,
        keep_running: bool,
    }

    impl FrameCallback for Recorder {
        fn on_frame(&mut self, step: FrameStep) -> bool {
            self.steps.push(step);
            self.keep_running
        }
    }

    #[test]
    fn forwards_browser_timestamp_as_nanoseconds() {
        let mut runtime = BrowserRuntime::new(Recorder::default());
        runtime.start();
        assert!(!runtime.on_animation_frame(12.5).expect("valid timestamp"));
        assert_eq!(
            runtime.callback().steps[0].timestamp,
            FrameTimestamp::from_nanos(12_500_000)
        );
    }

    #[test]
    fn rejects_invalid_timestamps_without_invoking_callback() {
        for timestamp in [f64::NAN, f64::INFINITY, -1.0, f64::MAX] {
            let mut runtime = BrowserRuntime::new(Recorder::default());
            runtime.start();
            assert_eq!(
                runtime.on_animation_frame(timestamp),
                Err(BrowserFrameError::InvalidTimestamp)
            );
            assert!(runtime.callback().steps.is_empty());
        }
    }

    #[test]
    fn rejects_backwards_timestamps() {
        let mut runtime = BrowserRuntime::new(Recorder {
            keep_running: true,
            ..Recorder::default()
        });
        runtime.start();
        runtime.on_animation_frame(10.0).expect("first frame");
        assert_eq!(
            runtime.on_animation_frame(9.0),
            Err(BrowserFrameError::Runtime(
                RuntimeError::NonMonotonicTimestamp
            ))
        );
        assert_eq!(runtime.callback().steps.len(), 1);
    }

    #[test]
    fn suspend_resume_resets_elapsed_background_time() {
        let mut runtime = BrowserRuntime::new(Recorder {
            keep_running: true,
            ..Recorder::default()
        });
        runtime.start();
        runtime.on_animation_frame(10.0).expect("first frame");
        runtime.suspend();
        assert_eq!(runtime.state(), RuntimeState::Suspended);
        assert!(!runtime.frame_requested());
        runtime.resume();
        runtime.on_animation_frame(10_000.0).expect("resumed frame");
        assert_eq!(runtime.callback().steps[1].delta_nanos, 0);
    }

    #[test]
    fn stop_is_terminal_and_does_not_request_frames() {
        let mut runtime = BrowserRuntime::new(Recorder::default());
        runtime.start();
        runtime.stop();
        runtime.request_frame();
        runtime.resume();
        assert_eq!(runtime.state(), RuntimeState::Stopped);
        assert!(!runtime.frame_requested());
    }
}

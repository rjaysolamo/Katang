#![forbid(unsafe_code)]
//! Coordinates the shared browser frame runtime with a host-owned Canvas 2D surface.

use crate::{BrowserCanvasHost, BrowserFrameError, BrowserRuntime, Canvas2DFrame};
use katang_runtime::{FrameCallback, RuntimeState};
use wasm_bindgen::JsValue;
use web_sys::HtmlCanvasElement;

/// Coordinates browser frame delivery and Canvas 2D surface lifecycle.
///
/// This type does not register DOM events or schedule animation frames. The
/// browser application remains responsible for forwarding visibility, resize,
/// and `requestAnimationFrame` events to these methods.
#[derive(Debug)]
pub struct BrowserHost<C> {
    runtime: BrowserRuntime<C>,
    canvas: BrowserCanvasHost,
}

impl<C> BrowserHost<C>
where
    C: FrameCallback,
{
    /// Creates a coordinated host around a browser-owned canvas and callback.
    pub fn new(canvas: HtmlCanvasElement, callback: C) -> Result<Self, JsValue> {
        Ok(Self {
            runtime: BrowserRuntime::new(callback),
            canvas: BrowserCanvasHost::new(canvas)?,
        })
    }

    /// Returns the shared runtime lifecycle state.
    #[must_use]
    pub const fn state(&self) -> RuntimeState {
        self.runtime.state()
    }

    /// Returns whether the browser host should request an animation frame.
    ///
    /// Frame demand is suppressed while the canvas is detached, suspended, or
    /// has zero physical dimensions. A later valid resize makes pending runtime
    /// frame demand visible to the host again.
    #[must_use]
    pub const fn frame_requested(&self) -> bool {
        self.runtime.frame_requested() && self.canvas.is_renderable()
    }

    /// Returns whether the canvas can currently receive frames.
    #[must_use]
    pub const fn is_renderable(&self) -> bool {
        self.canvas.is_renderable()
    }

    /// Returns the most recently observed physical canvas dimensions.
    #[must_use]
    pub const fn size(&self) -> Option<katang_render::RenderSize> {
        self.canvas.size()
    }

    /// Returns an immutable reference to the callback.
    #[must_use]
    pub const fn callback(&self) -> &C {
        self.runtime.callback()
    }

    /// Returns a mutable reference to the callback.
    pub fn callback_mut(&mut self) -> &mut C {
        self.runtime.callback_mut()
    }

    /// Starts frame delivery when the canvas has non-zero dimensions.
    pub fn start(&mut self) -> Result<(), JsValue> {
        if !self.canvas.is_renderable() {
            return Err(JsValue::from_str("canvas surface is not renderable"));
        }
        self.runtime.start();
        Ok(())
    }

    /// Forwards a browser animation-frame timestamp in milliseconds.
    ///
    /// The browser host must pass the timestamp supplied by
    /// `requestAnimationFrame` without creating a separate clock.
    pub fn on_animation_frame(&mut self, timestamp_ms: f64) -> Result<bool, BrowserFrameError> {
        if !self.canvas.is_renderable() {
            return Err(BrowserFrameError::SurfaceNotRenderable);
        }
        self.runtime.on_animation_frame(timestamp_ms)
    }

    /// Executes a translated frame on the coordinated canvas surface.
    pub fn render(&self, frame: &Canvas2DFrame) -> Result<(), JsValue> {
        if self.runtime.state() != RuntimeState::Running {
            return Err(JsValue::from_str("browser runtime is not running"));
        }
        self.canvas.render(frame)
    }

    /// Applies a browser-observed physical backing-store resize.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        self.canvas.resize(width, height)
    }

    /// Suspends both frame delivery and canvas rendering.
    pub fn suspend(&mut self) -> Result<(), JsValue> {
        self.canvas.suspend()?;
        self.runtime.suspend();
        Ok(())
    }

    /// Resumes both frame delivery and canvas rendering.
    pub fn resume(&mut self) -> Result<(), JsValue> {
        self.canvas.resume()?;
        self.runtime.resume();
        Ok(())
    }

    /// Requests another browser frame from the host scheduler.
    pub fn request_frame(&mut self) {
        self.runtime.request_frame();
    }

    /// Stops frame delivery and marks the canvas surface detached.
    pub fn detach(&mut self) -> Result<(), JsValue> {
        self.canvas.detach()?;
        self.runtime.stop();
        Ok(())
    }

    /// Permanently stops frame delivery without detaching the canvas.
    pub fn stop(&mut self) {
        self.runtime.stop();
    }
}

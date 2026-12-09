#![forbid(unsafe_code)]
//! Rust-native execution of translated frames on a browser-owned Canvas 2D context.

use crate::{BrowserCanvasSurface, BrowserSurfaceError, Canvas2DCommand, Canvas2DFrame};
use katang_render::RenderSize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// Owns a browser canvas handle and its acquired 2D context.
///
/// The browser host remains responsible for DOM insertion/removal, resize
/// observation, visibility events, and animation-frame scheduling.
#[derive(Debug)]
pub struct BrowserCanvasHost {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    surface: BrowserCanvasSurface,
}

impl BrowserCanvasHost {
    /// Acquires the canvas's existing or newly-created 2D context.
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let context = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("Canvas 2D context is unavailable"))?
            .dyn_into::<CanvasRenderingContext2d>()
            .map_err(|_| JsValue::from_str("canvas context is not CanvasRenderingContext2D"))?;

        let mut surface = BrowserCanvasSurface::new();
        surface
            .attach(RenderSize::new(canvas.width(), canvas.height()))
            .map_err(surface_error)?;

        Ok(Self {
            canvas,
            context,
            surface,
        })
    }

    /// Returns the most recently observed physical backing-store dimensions.
    #[must_use]
    pub const fn size(&self) -> Option<RenderSize> {
        self.surface.size()
    }

    /// Returns whether this canvas may receive a frame.
    #[must_use]
    pub const fn is_renderable(&self) -> bool {
        self.surface.is_renderable()
    }

    /// Updates the canvas backing store and the tracked physical dimensions.
    ///
    /// The lifecycle transition is validated before mutating the DOM canvas,
    /// so a resize attempted after detachment leaves the canvas unchanged.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        self.surface
            .resize(RenderSize::new(width, height))
            .map_err(surface_error)?;
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        Ok(())
    }

    /// Suspends rendering while the browser host reports the surface hidden.
    pub fn suspend(&mut self) -> Result<(), JsValue> {
        self.surface.suspend().map_err(surface_error)
    }

    /// Resumes rendering after the browser host reports the surface visible.
    pub fn resume(&mut self) -> Result<(), JsValue> {
        self.surface.resume().map_err(surface_error)
    }

    /// Marks the surface detached; the browser host still owns DOM removal.
    pub fn detach(&mut self) -> Result<(), JsValue> {
        self.surface.detach().map_err(surface_error)
    }

    /// Executes a translated frame in order on the acquired Canvas 2D context.
    ///
    /// The frame dimensions must match the current physical backing-store size.
    /// A detached, suspended, or zero-sized surface rejects frame submission.
    pub fn render(&self, frame: &Canvas2DFrame) -> Result<(), JsValue> {
        if !self.surface.is_renderable() {
            return Err(JsValue::from_str("canvas surface is not renderable"));
        }

        if self.surface.size() != Some(frame.size()) {
            return Err(JsValue::from_str("frame size does not match canvas size"));
        }

        let size = frame.size();
        for command in frame.commands() {
            match command {
                Canvas2DCommand::Clear { color } => {
                    self.context.clear_rect(
                        0.0,
                        0.0,
                        f64::from(size.width),
                        f64::from(size.height),
                    );
                    self.context.set_fill_style_str(&css_color(*color));
                    self.context
                        .fill_rect(0.0, 0.0, f64::from(size.width), f64::from(size.height));
                }
                Canvas2DCommand::FillRect { rect, color } => {
                    self.context.set_fill_style_str(&css_color(*color));
                    self.context
                        .fill_rect(rect.x, rect.y, rect.width, rect.height);
                }
            }
        }

        Ok(())
    }
}

fn css_color(color: crate::Canvas2DColor) -> String {
    format!(
        "rgba({:.0}, {:.0}, {:.0}, {})",
        color.red * 255.0,
        color.green * 255.0,
        color.blue * 255.0,
        color.alpha
    )
}

fn surface_error(error: BrowserSurfaceError) -> JsValue {
    JsValue::from_str(&error.to_string())
}

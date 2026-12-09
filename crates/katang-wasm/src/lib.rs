#![forbid(unsafe_code)]
//! Browser-host frame boundary for the Katang runtime.
//!
//! The browser owns `requestAnimationFrame` and its monotonic timestamp.
//! This crate converts that timestamp and forwards it to the shared runtime;
//! it does not access browser APIs or create a clock of its own.

pub mod canvas2d;
pub use canvas2d::{Canvas2DColor, Canvas2DCommand, Canvas2DError, Canvas2DFrame};

use katang_render::FrameTimestamp;
use katang_runtime::{FrameCallback, NativeRuntime, RuntimeError, RuntimeState};

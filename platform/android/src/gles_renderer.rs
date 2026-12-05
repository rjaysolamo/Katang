//! Minimal OpenGL ES 3 clear renderer for Android.
//!
//! This is the first GPU command path. Geometry rendering is intentionally
//! implemented in a later slice; this module establishes viewport, clear,
//! GL error handling, and EGL presentation.

use katang_visual::Color;

use super::egl_context::{EglContext, EglContextError};
use super::native_window::NativeWindow;

const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
const GL_NO_ERROR: u32 = 0;

#[link(name = "GLESv3")]
unsafe extern "C" {
    fn glViewport(x: i32, y: i32, width: i32, height: i32);
    fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32);
    fn glClear(mask: u32);
    fn glGetError() -> u32;
}

/// Errors returned by the Android GLES 3 clear renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlesRendererError {
    /// EGL display, context, or presentation failed.
    Egl(EglContextError),
    /// The target dimensions cannot be represented by GLES integer dimensions.
    DimensionsOutOfRange,
    /// OpenGL ES reported an error after a renderer operation.
    Gl(u32),
}

impl std::fmt::Display for GlesRendererError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Egl(error) => std::fmt::Display::fmt(error, formatter),
            Self::DimensionsOutOfRange => {
                formatter.write_str("GLES viewport dimensions are out of range")
            }
            Self::Gl(code) => write!(formatter, "OpenGL ES error ({code:#x})"),
        }
    }
}

impl std::error::Error for GlesRendererError {}

impl From<EglContextError> for GlesRendererError {
    fn from(error: EglContextError) -> Self {
        Self::Egl(error)
    }
}

/// An Android GLES 3 renderer that clears and presents its native surface.
///
/// The renderer owns the EGL context and native-window reference. It is
/// thread-bound and must be created, used, and dropped on its render thread.
pub struct GlesRenderer {
    context: EglContext,
}

impl GlesRenderer {
    /// Creates a GLES 3 renderer for an acquired native window.
    pub fn new(window: NativeWindow) -> Result<Self, GlesRendererError> {
        let context = EglContext::new(window)?;
        let width = i32::try_from(context.size().width)
            .map_err(|_| GlesRendererError::DimensionsOutOfRange)?;
        let height = i32::try_from(context.size().height)
            .map_err(|_| GlesRendererError::DimensionsOutOfRange)?;
        // SAFETY: EglContext has made its GLES 3 context current on this thread.
        unsafe { glViewport(0, 0, width, height) };
        check_gl()?;
        Ok(Self { context })
    }

    /// Returns the current physical-pixel render size.
    #[must_use]
    pub const fn size(&self) -> katang_render::RenderSize {
        self.context.size()
    }

    /// Clears the complete surface and presents it.
    pub fn clear(&mut self, color: Color) -> Result<(), GlesRendererError> {
        // SAFETY: the owned EGL context remains current on this render thread.
        unsafe {
            glClearColor(
                color.red as f32,
                color.green as f32,
                color.blue as f32,
                color.alpha as f32,
            );
            glClear(GL_COLOR_BUFFER_BIT);
        }
        check_gl()?;
        self.context.swap_buffers()?;
        Ok(())
    }
}

fn check_gl() -> Result<(), GlesRendererError> {
    // SAFETY: a GLES 3 context is current on the calling render thread.
    let error = unsafe { glGetError() };
    if error == GL_NO_ERROR {
        Ok(())
    } else {
        Err(GlesRendererError::Gl(error))
    }
}

//! Synchronous GLES framebuffer readback for Android parity diagnostics.

use katang_render::{Pixel, RenderSize};

use super::gles_renderer::GlesRendererError;

const GL_NO_ERROR: u32 = 0;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;

#[link(name = "GLESv3")]
unsafe extern "C" {
    fn glReadPixels(
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        format: u32,
        pixel_type: u32,
        pixels: *mut std::ffi::c_void,
    );
    fn glGetError() -> u32;
}

/// Errors returned while reading the GLES framebuffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlesReadbackError {
    /// A frame command failed before readback or presentation.
    Renderer(GlesRendererError),
    /// The render dimensions cannot be represented by GLES.
    DimensionsOutOfRange,
    /// The requested framebuffer byte count overflowed addressable memory.
    BufferTooLarge,
    /// Memory allocation for framebuffer pixels failed.
    AllocationFailed,
    /// OpenGL ES reported an error during framebuffer readback.
    Gl(u32),
}

impl std::fmt::Display for GlesReadbackError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Renderer(error) => std::fmt::Display::fmt(error, formatter),
            Self::DimensionsOutOfRange => {
                formatter.write_str("GLES readback dimensions are out of range")
            }
            Self::BufferTooLarge => formatter.write_str("GLES readback buffer is too large"),
            Self::AllocationFailed => {
                formatter.write_str("GLES readback buffer allocation failed")
            }
            Self::Gl(code) => write!(formatter, "OpenGL ES readback error ({code:#x})"),
        }
    }
}

impl std::error::Error for GlesReadbackError {}

impl From<GlesRendererError> for GlesReadbackError {
    fn from(error: GlesRendererError) -> Self {
        Self::Renderer(error)
    }
}

pub(super) fn read_pixels(size: RenderSize) -> Result<Vec<Pixel>, GlesReadbackError> {
    let width =
        i32::try_from(size.width).map_err(|_| GlesReadbackError::DimensionsOutOfRange)?;
    let height =
        i32::try_from(size.height).map_err(|_| GlesReadbackError::DimensionsOutOfRange)?;
    let pixel_count = (size.width as usize)
        .checked_mul(size.height as usize)
        .ok_or(GlesReadbackError::BufferTooLarge)?;
    let byte_count = pixel_count
        .checked_mul(4)
        .ok_or(GlesReadbackError::BufferTooLarge)?;

    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(byte_count)
        .map_err(|_| GlesReadbackError::AllocationFailed)?;
    bytes.resize(byte_count, 0);

    // SAFETY: a live GLES 3 context is current on this renderer thread. The
    // byte buffer has exactly width * height * 4 writable bytes, and RGBA8
    // readback writes four bytes per pixel.
    unsafe {
        glReadPixels(
            0,
            0,
            width,
            height,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            bytes.as_mut_ptr().cast(),
        );
    }
    // SAFETY: glGetError reports the preceding GLES readback operation.
    let error = unsafe { glGetError() };
    if error != GL_NO_ERROR {
        return Err(GlesReadbackError::Gl(error));
    }

    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(pixel_count)
        .map_err(|_| GlesReadbackError::AllocationFailed)?;
    for top_y in 0..size.height as usize {
        let source_y = size.height as usize - 1 - top_y;
        for x in 0..size.width as usize {
            let offset = (source_y * size.width as usize + x) * 4;
            pixels.push(Pixel {
                red: bytes[offset],
                green: bytes[offset + 1],
                blue: bytes[offset + 2],
                alpha: bytes[offset + 3],
            });
        }
    }
    Ok(pixels)
}

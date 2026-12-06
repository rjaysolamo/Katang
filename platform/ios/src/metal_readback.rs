//! Synchronous, diagnostic-only readback for iOS Metal validation.

use katang_render::Pixel;
use std::fmt;

/// Failures while copying a Metal texture into CPU-accessible memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalReadbackError {
    /// The source texture has zero dimensions.
    EmptyTexture,
    /// The source texture is not BGRA8Unorm.
    UnsupportedPixelFormat,
    /// The output byte count cannot be represented by the host address space.
    TextureTooLarge,
    /// Metal could not allocate the CPU-readable staging texture.
    StagingTextureUnavailable,
    /// Metal could not create a blit encoder.
    BlitEncoderUnavailable,
    /// Metal did not return a valid byte-buffer pointer.
    BufferUnavailable,
    /// The GPU failed while executing the compositor or readback commands.
    CommandExecutionFailed,
}

impl fmt::Display for MetalReadbackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTexture => {
                formatter.write_str("Metal readback texture dimensions must be non-zero")
            }
            Self::UnsupportedPixelFormat => {
                formatter.write_str("Metal readback requires a BGRA8Unorm texture")
            }
            Self::TextureTooLarge => {
                formatter.write_str("Metal readback texture is too large for host memory")
            }
            Self::StagingTextureUnavailable => {
                formatter.write_str("Metal could not allocate a shared readback texture")
            }
            Self::BlitEncoderUnavailable => {
                formatter.write_str("Metal could not create a readback blit encoder")
            }
            Self::BufferUnavailable => {
                formatter.write_str("Metal readback could not allocate its byte buffer")
            }
            Self::CommandExecutionFailed => {
                formatter.write_str("Metal command buffer failed during GPU execution")
            }
        }
    }
}

impl std::error::Error for MetalReadbackError {}

/// Invalid input to a CPU/Metal pixel comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelComparisonError {
    /// A row-major comparison requires a non-zero width.
    EmptyWidth,
    /// CPU and Metal output must contain the same number of pixels.
    PixelCountMismatch,
}

/// One byte-for-byte difference between CPU and Metal output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelMismatch {
    /// Row-major pixel index.
    pub index: usize,
    /// Pixel X coordinate.
    pub x: u32,
    /// Pixel Y coordinate.
    pub y: u32,
    /// Expected CPU reference pixel.
    pub expected: Pixel,
    /// Actual Metal readback pixel.
    pub actual: Pixel,
}

/// Compares row-major CPU and Metal pixels and returns every mismatch.
#[must_use]
pub fn compare_pixels(
    width: u32,
    expected: &[Pixel],
    actual: &[Pixel],
) -> Result<Vec<PixelMismatch>, PixelComparisonError> {
    if width == 0 {
        return Err(PixelComparisonError::EmptyWidth);
    }
    if expected.len() != actual.len() {
        return Err(PixelComparisonError::PixelCountMismatch);
    }
    let mut mismatches = Vec::new();

    for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
        if expected != actual {
            let Ok(x) = u32::try_from(index % width as usize) else {
                continue;
            };
            let Ok(y) = u32::try_from(index / width as usize) else {
                continue;
            };
            mismatches.push(PixelMismatch {
                index,
                x,
                y,
                expected: *expected,
                actual: *actual,
            });
        }
    }

    Ok(mismatches)
}

#[cfg(target_os = "ios")]
mod ios {
    use super::MetalReadbackError;
    use katang_render::Pixel;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLBlitCommandEncoder, MTLCommandBuffer, MTLCommandBufferStatus, MTLDevice, MTLOrigin,
        MTLPixelFormat, MTLRegion,
        MTLSize, MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
    };
    use std::ffi::c_void;
    use std::ptr::NonNull;

    /// Copies a private BGRA8 texture into CPU memory for diagnostics.
    ///
    /// This function allocates one shared staging texture and one command
    /// buffer, waits synchronously for the copy to complete, then reads and
    /// converts BGRA bytes to the CPU renderer's logical RGBA pixels. It is
    /// intended for validation and must not be called on a production frame
    /// path. The caller must ensure all prior GPU writes to `source` have
    /// completed before calling this function.
    pub fn readback_bgra8(
        device: &ProtocolObject<dyn MTLDevice>,
        command_buffer: &ProtocolObject<dyn MTLCommandBuffer>,
        source: &ProtocolObject<dyn MTLTexture>,
    ) -> Result<Vec<Pixel>, MetalReadbackError> {
        let width = source.width();
        let height = source.height();
        if width == 0 || height == 0 {
            return Err(MetalReadbackError::EmptyTexture);
        }
        if source.pixelFormat() != MTLPixelFormat::BGRA8Unorm {
            return Err(MetalReadbackError::UnsupportedPixelFormat);
        }
        let pixel_count = width
            .checked_mul(height)
            .ok_or(MetalReadbackError::TextureTooLarge)?;
        let byte_count = pixel_count
            .checked_mul(4)
            .ok_or(MetalReadbackError::TextureTooLarge)?;
        let row_bytes = width
            .checked_mul(4)
            .ok_or(MetalReadbackError::TextureTooLarge)?;

        let descriptor = unsafe {
            // SAFETY: Dimensions are non-zero and originate from the valid source texture.
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::BGRA8Unorm,
                width,
                height,
                false,
            )
        };
        descriptor.setStorageMode(MTLStorageMode::Shared);
        descriptor.setUsage(MTLTextureUsage::Unknown);
        let staging = device
            .newTextureWithDescriptor(&descriptor)
            .ok_or(MetalReadbackError::StagingTextureUnavailable)?;

        let blit = command_buffer
            .blitCommandEncoder()
            .ok_or(MetalReadbackError::BlitEncoderUnavailable)?;
        // SAFETY: Source and staging are distinct BGRA8 textures with equal dimensions.
        unsafe { blit.copyFromTexture_toTexture(source, &staging) };
        blit.endEncoding();
        command_buffer.commit();
        command_buffer.waitUntilCompleted();
        if command_buffer.status() != MTLCommandBufferStatus::Completed {
            return Err(MetalReadbackError::CommandExecutionFailed);
        }

        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(byte_count)
            .map_err(|_| MetalReadbackError::TextureTooLarge)?;
        bytes.resize(byte_count, 0);
        let pointer = NonNull::new(bytes.as_mut_ptr().cast::<c_void>())
            .ok_or(MetalReadbackError::BufferUnavailable)?;
        let region = MTLRegion {
            origin: MTLOrigin { x: 0, y: 0, z: 0 },
            size: MTLSize {
                width,
                height,
                depth: 1,
            },
        };
        // SAFETY: The staging texture is shared and the blit command buffer has completed.
        // The byte vector is writable, has width * height * 4 bytes, and uses width * 4 row stride.
        unsafe {
            staging.getBytes_bytesPerRow_fromRegion_mipmapLevel(pointer, row_bytes, region, 0);
        }

        Ok(bytes
            .chunks_exact(4)
            .map(|bgra| Pixel {
                red: bgra[2],
                green: bgra[1],
                blue: bgra[0],
                alpha: bgra[3],
            })
            .collect())
    }
}

#[cfg(target_os = "ios")]
pub use ios::readback_bgra8;

#[cfg(test)]
mod tests {
    use super::{compare_pixels, PixelComparisonError, PixelMismatch};
    use katang_render::Pixel;

    #[test]
    fn reports_every_mismatch_with_row_major_coordinates() {
        let expected = [
            Pixel {
                red: 1,
                green: 2,
                blue: 3,
                alpha: 4,
            },
            Pixel {
                red: 5,
                green: 6,
                blue: 7,
                alpha: 8,
            },
            Pixel {
                red: 9,
                green: 10,
                blue: 11,
                alpha: 12,
            },
        ];
        let actual = [
            expected[0],
            Pixel {
                red: 50,
                green: 6,
                blue: 7,
                alpha: 8,
            },
            Pixel {
                red: 9,
                green: 10,
                blue: 11,
                alpha: 0,
            },
        ];

        assert_eq!(
            compare_pixels(2, &expected, &actual),
            Ok(vec![
                PixelMismatch {
                    index: 1,
                    x: 1,
                    y: 0,
                    expected: expected[1],
                    actual: actual[1],
                },
                PixelMismatch {
                    index: 2,
                    x: 0,
                    y: 1,
                    expected: expected[2],
                    actual: actual[2],
                },
            ])
        );
    }

    #[test]
    fn identical_pixels_have_no_mismatches() {
        let pixels = [
            Pixel::default(),
            Pixel {
                red: 1,
                green: 2,
                blue: 3,
                alpha: 4,
            },
        ];
        assert_eq!(compare_pixels(2, &pixels, &pixels), Ok(Vec::new()));
    }

    #[test]
    fn invalid_width_or_different_lengths_do_not_report_mismatches() {
        let pixels = [Pixel::default()];
        assert_eq!(
            compare_pixels(0, &pixels, &pixels),
            Err(PixelComparisonError::EmptyWidth)
        );
        assert_eq!(
            compare_pixels(1, &pixels, &[]),
            Err(PixelComparisonError::PixelCountMismatch)
        );
    }
}

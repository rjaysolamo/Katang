//! Bounded offscreen render targets for exact Metal compositing.

use std::fmt;

/// Failures while allocating the Metal compositing targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalTargetsError {
    /// A compositing target must have non-zero dimensions.
    EmptyTarget,
    /// Metal could not allocate one of the offscreen textures.
    TextureUnavailable,
}

impl fmt::Display for MetalTargetsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTarget => {
                formatter.write_str("Metal compositing target dimensions must be non-zero")
            }
            Self::TextureUnavailable => {
                formatter.write_str("Metal could not allocate an offscreen compositing texture")
            }
        }
    }
}

impl std::error::Error for MetalTargetsError {}

#[cfg(target_os = "ios")]
mod ios {
    use super::MetalTargetsError;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTexture, MTLTextureDescriptor,
        MTLTextureUsage,
    };

    /// Owns two size-matched textures for ping-pong compositing.
    ///
    /// Both textures are private BGRA8 render targets and shader-readable.
    /// Keep this value alive until every command buffer referencing either
    /// texture has completed. Use one pair for one in-flight frame.
    pub struct MetalCompositingTargets {
        source: Retained<ProtocolObject<dyn MTLTexture>>,
        destination: Retained<ProtocolObject<dyn MTLTexture>>,
        width: u32,
        height: u32,
    }

    impl MetalCompositingTargets {
        /// Allocates the two textures required by the ping-pong render path.
        pub fn new(
            device: &ProtocolObject<dyn MTLDevice>,
            width: u32,
            height: u32,
        ) -> Result<Self, MetalTargetsError> {
            if width == 0 || height == 0 {
                return Err(MetalTargetsError::EmptyTarget);
            }

            let descriptor = unsafe {
                // SAFETY: Width and height are checked as non-zero and are
                // converted losslessly from u32 to NSUInteger on supported
                // iOS targets.
                MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                    MTLPixelFormat::BGRA8Unorm,
                    width as usize,
                    height as usize,
                    false,
                )
            };
            descriptor.setStorageMode(MTLStorageMode::Private);
            descriptor.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);

            let source = device
                .newTextureWithDescriptor(&descriptor)
                .ok_or(MetalTargetsError::TextureUnavailable)?;
            let destination = device
                .newTextureWithDescriptor(&descriptor)
                .ok_or(MetalTargetsError::TextureUnavailable)?;

            Ok(Self {
                source,
                destination,
                width,
                height,
            })
        }

        /// Returns the source texture for the next compositing pass.
        #[must_use]
        pub fn source(&self) -> &ProtocolObject<dyn MTLTexture> {
            &self.source
        }

        /// Returns the distinct destination texture for the next pass.
        #[must_use]
        pub fn destination(&self) -> &ProtocolObject<dyn MTLTexture> {
            &self.destination
        }

        /// Swaps source and destination roles after an encoded pass.
        pub fn swap(&mut self) {
            std::mem::swap(&mut self.source, &mut self.destination);
        }

        /// Returns the allocated target dimensions.
        #[must_use]
        pub const fn dimensions(&self) -> (u32, u32) {
            (self.width, self.height)
        }
    }
}

#[cfg(target_os = "ios")]
pub use ios::MetalCompositingTargets;

#[cfg(test)]
mod tests {
    use super::MetalTargetsError;

    #[test]
    fn target_errors_have_actionable_messages() {
        assert_eq!(
            MetalTargetsError::EmptyTarget.to_string(),
            "Metal compositing target dimensions must be non-zero"
        );
        assert_eq!(
            MetalTargetsError::TextureUnavailable.to_string(),
            "Metal could not allocate an offscreen compositing texture"
        );
    }
}

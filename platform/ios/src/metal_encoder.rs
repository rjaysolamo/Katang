//! Drawable-backed render-pass and encoder creation for the iOS Metal backend.

use std::fmt;

/// Failures that can occur while creating a drawable-backed render encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalEncoderError {
    /// Metal could not create a render command encoder for the supplied pass.
    EncoderUnavailable,
}

impl fmt::Display for MetalEncoderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EncoderUnavailable => {
                formatter.write_str("the Metal command buffer could not create a render encoder")
            }
        }
    }
}

impl std::error::Error for MetalEncoderError {}

#[cfg(target_os = "ios")]
mod ios {
    use super::MetalEncoderError;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLClearColor, MTLCommandBuffer, MTLDrawable, MTLLoadAction, MTLRenderCommandEncoder,
        MTLRenderPassDescriptor, MTLStoreAction,
    };
    use objc2_quartz_core::CAMetalDrawable;

    /// Creates a clear-only render encoder for a caller-owned drawable.
    ///
    /// The supplied command buffer and drawable remain owned by the caller.
    /// The returned encoder is retained and must be ended by a later renderer
    /// operation before the command buffer can be committed.
    ///
    /// The color attachment is cleared to opaque black and stored to the
    /// drawable texture. This function does not encode draw calls, end
    /// encoding, commit the command buffer, or present the drawable.
    pub fn create_clear_encoder(
        command_buffer: &ProtocolObject<dyn MTLCommandBuffer>,
        drawable: &ProtocolObject<dyn CAMetalDrawable>,
    ) -> Result<Retained<ProtocolObject<dyn MTLRenderCommandEncoder>>, MetalEncoderError> {
        let descriptor = MTLRenderPassDescriptor::renderPassDescriptor();
        let color_attachments = descriptor.colorAttachments();

        // SAFETY: Metal render-pass descriptors expose a fixed color
        // attachment array with index zero always valid.
        let color_attachment = unsafe { color_attachments.objectAtIndexedSubscript(0) };
        let texture = drawable.texture();

        color_attachment.setTexture(Some(&texture));
        color_attachment.setLoadAction(MTLLoadAction::Clear);
        color_attachment.setStoreAction(MTLStoreAction::Store);
        color_attachment.setClearColor(MTLClearColor {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
        });

        command_buffer
            .renderCommandEncoderWithDescriptor(&descriptor)
            .ok_or(MetalEncoderError::EncoderUnavailable)
    }
}

#[cfg(target_os = "ios")]
pub use ios::create_clear_encoder;

#[cfg(test)]
mod tests {
    use super::MetalEncoderError;

    #[test]
    fn encoder_error_has_an_actionable_message() {
        assert_eq!(
            MetalEncoderError::EncoderUnavailable.to_string(),
            "the Metal command buffer could not create a render encoder"
        );
    }
}

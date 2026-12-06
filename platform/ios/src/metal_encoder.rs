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
    use crate::metal::{MetalRectVertices, MetalVertex};
    use crate::metal_pipeline::MetalPipeline;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLClearColor, MTLCommandBuffer, MTLLoadAction, MTLPrimitiveType, MTLRenderCommandEncoder,
        MTLRenderPassDescriptor, MTLStoreAction,
    };
    use objc2_quartz_core::CAMetalDrawable;
    use std::ffi::c_void;
    use std::mem::size_of_val;
    use std::ptr::NonNull;

    /// Encodes one prepared rectangle using the supplied pipeline.
    ///
    /// Metal copies the small vertex array into encoder-managed storage before
    /// this function returns, so the caller may release the prepared geometry.
    pub fn encode_rectangle(
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        pipeline: &MetalPipeline,
        rectangle: &MetalRectVertices,
    ) {
        let vertices: &[MetalVertex; 6] = &rectangle.vertices;
        let bytes = NonNull::from(&vertices[0]).cast::<c_void>();
        encoder.setRenderPipelineState(pipeline.state());

        // SAFETY: MetalVertex is repr(C) and matches the shader's packed_float
        // fields (2 + 4 f32 values). The six-element array is contiguous and
        // remains alive for the duration of this call. setVertexBytes copies
        // the bytes before returning; the payload is below Metal's 4 KiB limit.
        unsafe {
            encoder.setVertexBytes_length_atIndex(bytes, size_of_val(vertices), 0);
        }
        // SAFETY: The vertex bytes bound at index zero contain exactly six
        // vertices, and the draw count is fixed to that array's length.
        unsafe {
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 6);
        }
    }

    /// Encodes every prepared command in its original frame order.
    ///
    /// Clear commands are represented as full-target rectangle draws. Blending
    /// remains disabled by the current pipeline, so translucent fill parity
    /// with the CPU renderer is not yet provided.
    pub fn encode_prepared_frame(
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        pipeline: &MetalPipeline,
        frame: &crate::metal::PreparedFrame,
    ) -> Result<(), crate::metal::MetalPrepareError> {
        use crate::metal::PreparedCommand;
        use katang_render::Rect;

        let size = frame.size();
        let full_target = Rect::new(0.0, 0.0, f64::from(size.width), f64::from(size.height));

        for command in frame.commands() {
            let (rect, color) = match *command {
                PreparedCommand::Clear(color) => (full_target, color),
                PreparedCommand::FillRect { rect, color } => (rect, color),
            };
            let geometry = MetalRectVertices::new(rect, color, size)?;
            encode_rectangle(encoder, pipeline, &geometry);
        }

        Ok(())
    }

    /// Creates a render encoder with an initial clear for a caller-owned drawable.
    ///
    /// The supplied command buffer and drawable remain owned by the caller.
    /// The returned encoder is retained and must be ended by a later renderer
    /// operation before the command buffer can be committed.
    ///
    /// The color attachment is cleared to opaque black and stored to the
    /// drawable texture. The returned encoder can accept subsequent draw
    /// calls. This function does not end encoding, commit the command buffer,
    /// or present the drawable.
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
pub use ios::{create_clear_encoder, encode_prepared_frame, encode_rectangle};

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

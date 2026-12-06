//! Drawable-backed render-pass and encoder creation for the iOS Metal backend.

use std::fmt;

/// Failures that can occur while creating a drawable-backed render encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalEncoderError {
    /// Metal could not create a render command encoder for the supplied pass.
    EncoderUnavailable,
    /// Metal could not create a blit command encoder.
    BlitEncoderUnavailable,
    /// The frame and offscreen target dimensions differ.
    TargetSizeMismatch,
    /// The drawable and offscreen target dimensions differ.
    DrawableSizeMismatch,
    /// The drawable does not use BGRA8Unorm.
    UnsupportedDrawablePixelFormat,
    /// Prepared rectangle geometry could not be encoded.
    InvalidGeometry,
}

impl fmt::Display for MetalEncoderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EncoderUnavailable => {
                formatter.write_str("the Metal command buffer could not create a render encoder")
            }
            Self::BlitEncoderUnavailable => {
                formatter.write_str("the Metal command buffer could not create a blit encoder")
            }
            Self::TargetSizeMismatch => {
                formatter.write_str("the Metal frame and compositing target dimensions differ")
            }
            Self::DrawableSizeMismatch => {
                formatter.write_str("the Metal drawable and compositing target dimensions differ")
            }
            Self::UnsupportedDrawablePixelFormat => {
                formatter.write_str("the Metal drawable must use BGRA8Unorm")
            }
            Self::InvalidGeometry => {
                formatter.write_str("the prepared Metal rectangle geometry is invalid")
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
    use crate::metal_targets::MetalCompositingTargets;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLBlitCommandEncoder, MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLLoadAction,
        MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor, MTLStoreAction,
        MTLPixelFormat, MTLTexture,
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

    fn texture_encoder(
        command_buffer: &ProtocolObject<dyn MTLCommandBuffer>,
        texture: &ProtocolObject<dyn MTLTexture>,
        action: MTLLoadAction,
        clear: MTLClearColor,
    ) -> Result<Retained<ProtocolObject<dyn MTLRenderCommandEncoder>>, MetalEncoderError> {
        let descriptor = MTLRenderPassDescriptor::renderPassDescriptor();
        let attachments = descriptor.colorAttachments();
        // SAFETY: Metal exposes a fixed color-attachment array with index zero.
        let attachment = unsafe { attachments.objectAtIndexedSubscript(0) };
        attachment.setTexture(Some(texture));
        attachment.setLoadAction(action);
        attachment.setStoreAction(MTLStoreAction::Store);
        attachment.setClearColor(clear);
        command_buffer
            .renderCommandEncoderWithDescriptor(&descriptor)
            .ok_or(MetalEncoderError::EncoderUnavailable)
    }

    fn copy_texture(
        command_buffer: &ProtocolObject<dyn MTLCommandBuffer>,
        source: &ProtocolObject<dyn MTLTexture>,
        destination: &ProtocolObject<dyn MTLTexture>,
    ) -> Result<(), MetalEncoderError> {
        let blit = command_buffer
            .blitCommandEncoder()
            .ok_or(MetalEncoderError::BlitEncoderUnavailable)?;
        // SAFETY: Source and destination are distinct retained BGRA8 textures with matching dimensions and formats; both remain alive through command completion.
        unsafe { blit.copyFromTexture_toTexture(source, destination) };
        blit.endEncoding();
        Ok(())
    }

    fn composite_rectangle(
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        pipeline: &MetalPipeline,
        previous: &ProtocolObject<dyn MTLTexture>,
        rectangle: &MetalRectVertices,
    ) {
        let vertices: &[MetalVertex; 6] = &rectangle.vertices;
        let bytes = NonNull::from(&vertices[0]).cast::<c_void>();
        encoder.setRenderPipelineState(pipeline.composite_state());
        // SAFETY: The retained previous texture remains alive through command completion; texture index zero matches the fragment shader.
        unsafe { encoder.setFragmentTexture_atIndex(Some(previous), 0) };
        // SAFETY: MetalVertex is repr(C), matches the packed shader input, and Metal copies the six-vertex payload during this call.
        unsafe { encoder.setVertexBytes_length_atIndex(bytes, size_of_val(vertices), 0) };
        // SAFETY: Exactly six vertices are bound at vertex buffer index zero.
        unsafe { encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 6) };
    }

    /// Encodes ordered Clear and FillRect commands through two offscreen textures.
    ///
    /// The source target is reset to transparent each frame. Clear uses a
    /// render-pass replacement clear. FillRect copies the previous image to
    /// the destination, then samples the source while drawing only the rectangle
    /// into the destination. The final image is blitted to the drawable. Keep
    /// targets alive until GPU completion.
    pub fn encode_composited_frame(
        command_buffer: &ProtocolObject<dyn MTLCommandBuffer>,
        pipeline: &MetalPipeline,
        frame: &crate::metal::PreparedFrame,
        targets: &mut MetalCompositingTargets,
        drawable: &ProtocolObject<dyn CAMetalDrawable>,
    ) -> Result<(), MetalEncoderError> {
        use crate::metal::PreparedCommand;
        let size = frame.size();
        if targets.dimensions() != (size.width, size.height) {
            return Err(MetalEncoderError::TargetSizeMismatch);
        }
        let output = drawable.texture();
        if output.width() != size.width as usize || output.height() != size.height as usize {
            return Err(MetalEncoderError::DrawableSizeMismatch);
        }
        if output.pixelFormat() != MTLPixelFormat::BGRA8Unorm {
            return Err(MetalEncoderError::UnsupportedDrawablePixelFormat);
        }
        let transparent = MTLClearColor {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.0,
        };
        let initial = texture_encoder(
            command_buffer,
            targets.source(),
            MTLLoadAction::Clear,
            transparent,
        )?;
        initial.endEncoding();
        for command in frame.commands() {
            match *command {
                PreparedCommand::Clear(color) => {
                    let clear = MTLClearColor {
                        red: f64::from(color.red) / 255.0,
                        green: f64::from(color.green) / 255.0,
                        blue: f64::from(color.blue) / 255.0,
                        alpha: f64::from(color.alpha) / 255.0,
                    };
                    let encoder = texture_encoder(
                        command_buffer,
                        targets.destination(),
                        MTLLoadAction::Clear,
                        clear,
                    )?;
                    encoder.endEncoding();
                    targets.swap();
                }
                PreparedCommand::FillRect { rect, color } => {
                    copy_texture(command_buffer, targets.source(), targets.destination())?;
                    let encoder = texture_encoder(
                        command_buffer,
                        targets.destination(),
                        MTLLoadAction::Load,
                        transparent,
                    )?;
                    let geometry = MetalRectVertices::new(rect, color, size)
                        .map_err(|_| MetalEncoderError::InvalidGeometry)?;
                    composite_rectangle(&encoder, pipeline, targets.source(), &geometry);
                    encoder.endEncoding();
                    targets.swap();
                }
            }
        }
        let output = drawable.texture();
        copy_texture(command_buffer, targets.source(), &output)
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
pub use ios::{
    create_clear_encoder, encode_composited_frame, encode_prepared_frame, encode_rectangle,
};

#[cfg(test)]
mod tests {
    use super::MetalEncoderError;

    #[test]
    fn encoder_errors_have_actionable_messages() {
        assert_eq!(
            MetalEncoderError::EncoderUnavailable.to_string(),
            "the Metal command buffer could not create a render encoder"
        );
        assert_eq!(
            MetalEncoderError::DrawableSizeMismatch.to_string(),
            "the Metal drawable and compositing target dimensions differ"
        );
        assert_eq!(
            MetalEncoderError::UnsupportedDrawablePixelFormat.to_string(),
            "the Metal drawable must use BGRA8Unorm"
        );
    }
}

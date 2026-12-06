//! Metal render-encoder completion and drawable submission for iOS.

#[cfg(target_os = "ios")]
mod ios {
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{MTLCommandBuffer, MTLCommandEncoder, MTLRenderCommandEncoder};
    use objc2_quartz_core::CAMetalDrawable;

    /// Ends a render encoder and consumes its retained handle.
    ///
    /// Metal's `endEncoding` operation is infallible. Consuming the retained
    /// handle makes the normal frame path explicit: the encoder is ended once
    /// and cannot be reused through this ownership token.
    pub fn end_render_encoding(encoder: Retained<ProtocolObject<dyn MTLRenderCommandEncoder>>) {
        encoder.endEncoding();
    }

    /// Schedules drawable presentation and commits its command buffer.
    ///
    /// The function consumes both retained handles to make the normal
    /// submission path single-use. The caller must end every encoder created
    /// for this command buffer before calling this function, and must not
    /// submit the same command buffer through another retained clone.
    ///
    /// Metal's `presentDrawable:` registers presentation on the command
    /// buffer; `commit` then submits the encoded work. Both operations are
    /// infallible at the API boundary, so this function does not manufacture
    /// an error result. GPU execution failures are reported asynchronously by
    /// Metal and are outside this submission call.
    pub fn present_and_commit(
        command_buffer: Retained<ProtocolObject<dyn MTLCommandBuffer>>,
        drawable: Retained<ProtocolObject<dyn CAMetalDrawable>>,
    ) {
        command_buffer.presentDrawable(drawable.as_ref());
        command_buffer.commit();
    }
}

#[cfg(target_os = "ios")]
pub use ios::{end_render_encoding, present_and_commit};

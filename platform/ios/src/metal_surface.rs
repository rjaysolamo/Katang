//! Host-owned CAMetalLayer attachment for the iOS Metal backend.

#[cfg(target_os = "ios")]
mod ios {
    use crate::metal_context::MetalContext;
    use objc2::rc::Retained;
    use objc2_quartz_core::CAMetalLayer;
    use objc2_metal::MTLPixelFormat;

    /// Retains a host-provided Metal layer configured for KATANG rendering.
    ///
    /// The host remains responsible for the view, layer hierarchy, lifecycle,
    /// and drawable size. This type only binds the layer to the context device
    /// and establishes the initial BGRA8 render-target contract.
    pub struct MetalSurface {
        layer: Retained<CAMetalLayer>,
    }

    impl MetalSurface {
        /// Attaches a host-owned layer to the context's Metal device.
        ///
        /// The layer must already belong to the host's view hierarchy. The
        /// caller must invoke this on the renderer's serialized owning thread.
        pub fn attach(layer: Retained<CAMetalLayer>, context: &MetalContext) -> Self {
            layer.setDevice(Some(context.device()));
            layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            layer.setFramebufferOnly(true);

            Self { layer }
        }

        /// Borrows the retained host layer.
        #[must_use]
        pub fn layer(&self) -> &CAMetalLayer {
            &self.layer
        }
    }
}

#[cfg(target_os = "ios")]
pub use ios::MetalSurface;

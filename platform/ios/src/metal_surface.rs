//! Host-owned CAMetalLayer attachment for the iOS Metal backend.

#[cfg(target_os = "ios")]
mod ios {
    use crate::metal_context::MetalContext;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::MTLPixelFormat;
    use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};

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
            // The compositing path blits its completed offscreen texture to the drawable.
            layer.setFramebufferOnly(false);
            layer.setAllowsNextDrawableTimeout(true);

            Self { layer }
        }

        /// Borrows the retained host layer.
        #[must_use]
        pub fn layer(&self) -> &CAMetalLayer {
            &self.layer
        }

        /// Attempts to acquire the next drawable without waiting indefinitely.
        ///
        /// Returns `None` when the layer cannot currently provide a drawable,
        /// including when its drawable size is zero or its drawable pool is
        /// temporarily exhausted. Call only when ready to render a frame, and
        /// release the returned drawable as soon as its GPU work is complete.
        /// The caller must serialize this operation with other surface access.
        #[must_use]
        pub fn acquire_drawable(&self) -> Option<Retained<ProtocolObject<dyn CAMetalDrawable>>> {
            self.layer.nextDrawable()
        }
    }
}

#[cfg(target_os = "ios")]
pub use ios::MetalSurface;

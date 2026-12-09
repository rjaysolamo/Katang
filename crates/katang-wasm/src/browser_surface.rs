#![forbid(unsafe_code)]
//! Host-independent browser canvas attachment and resize lifecycle.
//!
//! This state machine does not acquire a DOM element or graphics context.
//! The browser host owns those resources and mirrors their lifecycle here.

use katang_render::RenderSize;

/// Browser-owned canvas lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserSurfaceState {
    /// No canvas surface is attached.
    Detached,
    /// A canvas is attached and the document is visible.
    Attached,
    /// A canvas is attached but frame delivery is suspended by the host.
    Suspended,
}

/// Errors returned by invalid browser surface lifecycle transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserSurfaceError {
    /// An attach operation was requested while a surface was already attached.
    AlreadyAttached,
    /// An operation requiring an attached surface was requested while detached.
    NotAttached,
    /// Resume was requested when the surface was not suspended.
    NotSuspended,
    /// Suspend was requested when the surface was not attached.
    NotActive,
}

impl std::fmt::Display for BrowserSurfaceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyAttached => formatter.write_str("browser canvas is already attached"),
            Self::NotAttached => formatter.write_str("browser canvas is not attached"),
            Self::NotSuspended => formatter.write_str("browser canvas is not suspended"),
            Self::NotActive => formatter.write_str("browser canvas is not active"),
        }
    }
}

impl std::error::Error for BrowserSurfaceError {}

/// Tracks host-owned browser canvas attachment, visibility, and physical size.
///
/// A zero-sized canvas is valid lifecycle input but is not renderable. The host
/// should update this state after observing the canvas backing-store dimensions.
/// CSS layout dimensions must be converted to physical pixels by the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrowserCanvasSurface {
    state: BrowserSurfaceState,
    size: Option<RenderSize>,
}

impl Default for BrowserCanvasSurface {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserCanvasSurface {
    /// Creates a detached browser surface.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: BrowserSurfaceState::Detached,
            size: None,
        }
    }

    /// Returns the current attachment and visibility state.
    #[must_use]
    pub const fn state(&self) -> BrowserSurfaceState {
        self.state
    }

    /// Returns the last observed physical backing-store size, if attached.
    #[must_use]
    pub const fn size(&self) -> Option<RenderSize> {
        self.size
    }

    /// Returns whether the host may submit a frame to this surface.
    #[must_use]
    pub const fn is_renderable(&self) -> bool {
        matches!(self.state, BrowserSurfaceState::Attached)
            && matches!(self.size, Some(size) if size.width > 0 && size.height > 0)
    }

    /// Records attachment of a host-owned canvas and its physical dimensions.
    ///
    /// Zero dimensions are accepted and make the surface non-renderable until
    /// a later non-zero resize is observed.
    pub fn attach(&mut self, size: RenderSize) -> Result<(), BrowserSurfaceError> {
        if self.state != BrowserSurfaceState::Detached {
            return Err(BrowserSurfaceError::AlreadyAttached);
        }

        self.state = BrowserSurfaceState::Attached;
        self.size = Some(size);
        Ok(())
    }

    /// Updates physical backing-store dimensions after a host resize event.
    ///
    /// A zero-sized resize suspends rendering without changing visibility
    /// state. A later non-zero resize makes an attached, visible surface
    /// renderable again.
    pub fn resize(&mut self, size: RenderSize) -> Result<(), BrowserSurfaceError> {
        if self.state == BrowserSurfaceState::Detached {
            return Err(BrowserSurfaceError::NotAttached);
        }

        self.size = Some(size);
        Ok(())
    }

    /// Suspends rendering while preserving the most recently observed size.
    pub fn suspend(&mut self) -> Result<(), BrowserSurfaceError> {
        match self.state {
            BrowserSurfaceState::Attached => {
                self.state = BrowserSurfaceState::Suspended;
                Ok(())
            }
            BrowserSurfaceState::Detached => Err(BrowserSurfaceError::NotAttached),
            BrowserSurfaceState::Suspended => Err(BrowserSurfaceError::NotActive),
        }
    }

    /// Resumes rendering after the host reports that the document is visible.
    pub fn resume(&mut self) -> Result<(), BrowserSurfaceError> {
        match self.state {
            BrowserSurfaceState::Suspended => {
                self.state = BrowserSurfaceState::Attached;
                Ok(())
            }
            BrowserSurfaceState::Detached => Err(BrowserSurfaceError::NotAttached),
            BrowserSurfaceState::Attached => Err(BrowserSurfaceError::NotSuspended),
        }
    }

    /// Records that the host detached and released its canvas resources.
    pub fn detach(&mut self) -> Result<(), BrowserSurfaceError> {
        if self.state == BrowserSurfaceState::Detached {
            return Err(BrowserSurfaceError::NotAttached);
        }

        self.state = BrowserSurfaceState::Detached;
        self.size = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{BrowserCanvasSurface, BrowserSurfaceError, BrowserSurfaceState};
    use katang_render::RenderSize;

    #[test]
    fn new_surface_is_detached_and_not_renderable() {
        let surface = BrowserCanvasSurface::new();
        assert_eq!(surface.state(), BrowserSurfaceState::Detached);
        assert_eq!(surface.size(), None);
        assert!(!surface.is_renderable());
    }

    #[test]
    fn attach_and_resize_track_physical_dimensions() {
        let mut surface = BrowserCanvasSurface::new();
        surface.attach(RenderSize::new(640, 360)).expect("attach");
        assert_eq!(surface.size(), Some(RenderSize::new(640, 360)));
        assert!(surface.is_renderable());

        surface.resize(RenderSize::new(1280, 720)).expect("resize");
        assert_eq!(surface.size(), Some(RenderSize::new(1280, 720)));
        assert!(surface.is_renderable());
    }

    #[test]
    fn zero_sized_surface_is_attached_but_not_renderable() {
        let mut surface = BrowserCanvasSurface::new();
        surface.attach(RenderSize::new(0, 0)).expect("attach");
        assert_eq!(surface.state(), BrowserSurfaceState::Attached);
        assert!(!surface.is_renderable());

        surface.resize(RenderSize::new(320, 200)).expect("resize");
        assert!(surface.is_renderable());

        surface
            .resize(RenderSize::new(0, 200))
            .expect("zero resize");
        assert!(!surface.is_renderable());
    }

    #[test]
    fn suspend_and_resume_preserve_surface_size() {
        let mut surface = BrowserCanvasSurface::new();
        surface.attach(RenderSize::new(640, 360)).expect("attach");
        surface.suspend().expect("suspend");
        assert_eq!(surface.state(), BrowserSurfaceState::Suspended);
        assert_eq!(surface.size(), Some(RenderSize::new(640, 360)));
        assert!(!surface.is_renderable());

        surface.resume().expect("resume");
        assert!(surface.is_renderable());
    }

    #[test]
    fn detach_clears_size_and_allows_reattach() {
        let mut surface = BrowserCanvasSurface::new();
        surface.attach(RenderSize::new(640, 360)).expect("attach");
        surface.detach().expect("detach");
        assert_eq!(surface.state(), BrowserSurfaceState::Detached);
        assert_eq!(surface.size(), None);
        assert!(!surface.is_renderable());

        surface.attach(RenderSize::new(320, 200)).expect("reattach");
        assert!(surface.is_renderable());
    }

    #[test]
    fn invalid_transitions_are_rejected() {
        let mut surface = BrowserCanvasSurface::new();
        assert_eq!(
            surface.resize(RenderSize::new(1, 1)),
            Err(BrowserSurfaceError::NotAttached)
        );
        assert_eq!(surface.suspend(), Err(BrowserSurfaceError::NotAttached));
        assert_eq!(surface.resume(), Err(BrowserSurfaceError::NotAttached));
        assert_eq!(surface.detach(), Err(BrowserSurfaceError::NotAttached));

        surface.attach(RenderSize::new(1, 1)).expect("attach");
        assert_eq!(
            surface.attach(RenderSize::new(2, 2)),
            Err(BrowserSurfaceError::AlreadyAttached)
        );
        assert_eq!(surface.resume(), Err(BrowserSurfaceError::NotSuspended));

        surface.suspend().expect("suspend");
        assert_eq!(surface.suspend(), Err(BrowserSurfaceError::NotActive));
    }
}

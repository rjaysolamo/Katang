//! Android EGL display, ES 3 context, and native-window surface ownership.
//!
//! All EGL handles are created, used, and destroyed on the thread that owns
//! the supplied NativeWindow. This module deliberately contains the Android
//! FFI boundary; shared KATANG crates remain platform-independent.

use std::ffi::c_void;
use std::ptr;

use katang_render::RenderSize;

use super::native_window::{NativeWindow, NativeWindowError};

type EglBoolean = u32;
type EglDisplay = *mut c_void;
type EglConfig = *mut c_void;
type EglSurface = *mut c_void;
type EglContextHandle = *mut c_void;

const EGL_FALSE: EglBoolean = 0;
const EGL_NONE: i32 = 0x3038;
const EGL_DEFAULT_DISPLAY: *mut c_void = ptr::null_mut();
const EGL_NO_DISPLAY: EglDisplay = ptr::null_mut();
const EGL_NO_SURFACE: EglSurface = ptr::null_mut();
const EGL_NO_CONTEXT: EglContextHandle = ptr::null_mut();
const EGL_RED_SIZE: i32 = 0x3024;
const EGL_GREEN_SIZE: i32 = 0x3023;
const EGL_BLUE_SIZE: i32 = 0x3022;
const EGL_ALPHA_SIZE: i32 = 0x3021;
const EGL_SURFACE_TYPE: i32 = 0x3033;
const EGL_WINDOW_BIT: i32 = 0x0004;
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
const EGL_OPENGL_ES3_BIT: i32 = 0x0040;
const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
const EGL_OPENGL_ES_API: u32 = 0x30A0;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(display_id: *mut c_void) -> EglDisplay;
    fn eglInitialize(display: EglDisplay, major: *mut i32, minor: *mut i32) -> EglBoolean;
    fn eglChooseConfig(
        display: EglDisplay,
        attributes: *const i32,
        configs: *mut EglConfig,
        config_size: i32,
        config_count: *mut i32,
    ) -> EglBoolean;
    fn eglCreateWindowSurface(
        display: EglDisplay,
        config: EglConfig,
        window: *mut c_void,
        attributes: *const i32,
    ) -> EglSurface;
    fn eglCreateContext(
        display: EglDisplay,
        config: EglConfig,
        share_context: EglContextHandle,
        attributes: *const i32,
    ) -> EglContextHandle;
    fn eglMakeCurrent(
        display: EglDisplay,
        draw: EglSurface,
        read: EglSurface,
        context: EglContextHandle,
    ) -> EglBoolean;
    fn eglDestroySurface(display: EglDisplay, surface: EglSurface) -> EglBoolean;
    fn eglDestroyContext(display: EglDisplay, context: EglContextHandle) -> EglBoolean;
    fn eglTerminate(display: EglDisplay) -> EglBoolean;
    fn eglSwapBuffers(display: EglDisplay, surface: EglSurface) -> EglBoolean;
    fn eglBindAPI(api: u32) -> EglBoolean;
    fn eglGetError() -> i32;
}

/// Failure while creating or managing the Android EGL context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EglContextError {
    /// Native-window ownership or dimension validation failed.
    NativeWindow(NativeWindowError),
    /// Android could not provide the default EGL display.
    DisplayUnavailable(i32),
    /// EGL could not initialize the display.
    DisplayInitialization(i32),
    /// EGL could not bind the OpenGL ES client API.
    ApiBinding(i32),
    /// No EGL configuration supports an RGBA window and OpenGL ES 3.
    ConfigUnavailable(i32),
    /// EGL could not create a window surface.
    SurfaceCreation(i32),
    /// EGL could not create an OpenGL ES 3 context.
    ContextCreation(i32),
    /// EGL could not make the new context current.
    MakeCurrent(i32),
    /// EGL could not present the rendered back buffer.
    BufferSwap(i32),
}

impl std::fmt::Display for EglContextError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NativeWindow(error) => std::fmt::Display::fmt(error, formatter),
            Self::DisplayUnavailable(code) => {
                write!(formatter, "EGL display unavailable ({code:#x})")
            }
            Self::DisplayInitialization(code) => {
                write!(formatter, "EGL display initialization failed ({code:#x})")
            }
            Self::ApiBinding(code) => {
                write!(formatter, "EGL OpenGL ES API binding failed ({code:#x})")
            }
            Self::ConfigUnavailable(code) => {
                write!(
                    formatter,
                    "EGL ES 3 window configuration unavailable ({code:#x})"
                )
            }
            Self::SurfaceCreation(code) => {
                write!(formatter, "EGL window surface creation failed ({code:#x})")
            }
            Self::ContextCreation(code) => {
                write!(formatter, "EGL ES 3 context creation failed ({code:#x})")
            }
            Self::MakeCurrent(code) => write!(formatter, "EGL make-current failed ({code:#x})"),
            Self::BufferSwap(code) => write!(formatter, "EGL buffer swap failed ({code:#x})"),
        }
    }
}

impl std::error::Error for EglContextError {}

impl From<NativeWindowError> for EglContextError {
    fn from(error: NativeWindowError) -> Self {
        Self::NativeWindow(error)
    }
}

/// An initialized EGL display, ES 3 context, and window surface.
///
/// The owned native-window reference is retained for the entire EGL surface
/// lifetime. The value is thread-bound through NativeWindow and must be
/// dropped on its creating render thread.
pub struct EglContext {
    display: EglDisplay,
    surface: EglSurface,
    context: EglContextHandle,
    config: EglConfig,
    window: NativeWindow,
    size: RenderSize,
    version: (i32, i32),
}

impl EglContext {
    /// Initializes EGL and makes an OpenGL ES 3 context current for the window.
    pub fn new(window: NativeWindow) -> Result<Self, EglContextError> {
        let size = window.size()?;
        // SAFETY: EGL_DEFAULT_DISPLAY is the Android NDK default display token.
        let display = unsafe { eglGetDisplay(EGL_DEFAULT_DISPLAY) };
        if display == EGL_NO_DISPLAY {
            // SAFETY: eglGetError is valid after an EGL call.
            return Err(EglContextError::DisplayUnavailable(unsafe {
                eglGetError()
            }));
        }

        let mut major = 0;
        let mut minor = 0;
        // SAFETY: display is a non-null handle returned by eglGetDisplay and
        // major/minor are valid writable output pointers.
        if unsafe { eglInitialize(display, &mut major, &mut minor) } == EGL_FALSE {
            // SAFETY: eglGetError reports the preceding EGL failure.
            return Err(EglContextError::DisplayInitialization(unsafe {
                eglGetError()
            }));
        }

        // SAFETY: display is initialized and OpenGL ES is a valid EGL client API.
        if unsafe { eglBindAPI(EGL_OPENGL_ES_API) } == EGL_FALSE {
            // SAFETY: eglGetError reports the preceding EGL failure.
            let error = unsafe { eglGetError() };
            // SAFETY: this constructor owns the initialized display.
            unsafe { eglTerminate(display) };
            return Err(EglContextError::ApiBinding(error));
        }

        let attributes = [
            EGL_SURFACE_TYPE,
            EGL_WINDOW_BIT,
            EGL_RENDERABLE_TYPE,
            EGL_OPENGL_ES3_BIT,
            EGL_RED_SIZE,
            8,
            EGL_GREEN_SIZE,
            8,
            EGL_BLUE_SIZE,
            8,
            EGL_ALPHA_SIZE,
            8,
            EGL_NONE,
        ];
        let mut config = ptr::null_mut();
        let mut config_count = 0;
        // SAFETY: display is initialized; attributes is EGL_NONE-terminated;
        // config and config_count are valid output pointers.
        let configured = unsafe {
            eglChooseConfig(
                display,
                attributes.as_ptr(),
                &mut config,
                1,
                &mut config_count,
            )
        };
        if configured == EGL_FALSE || config_count < 1 || config.is_null() {
            // SAFETY: eglGetError reports the preceding EGL failure.
            let error = unsafe { eglGetError() };
            // SAFETY: this constructor owns the initialized display.
            unsafe { eglTerminate(display) };
            return Err(EglContextError::ConfigUnavailable(error));
        }

        // SAFETY: config belongs to display and window retains a live NDK
        // reference for the lifetime of the EGL surface.
        let surface =
            unsafe { eglCreateWindowSurface(display, config, window.as_ptr().cast(), ptr::null()) };
        if surface == EGL_NO_SURFACE {
            // SAFETY: eglGetError reports the preceding EGL failure.
            let error = unsafe { eglGetError() };
            // SAFETY: display was initialized by this constructor.
            unsafe { eglTerminate(display) };
            return Err(EglContextError::SurfaceCreation(error));
        }

        let context_attributes = [EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE];
        // SAFETY: config belongs to display and the attributes are terminated.
        let context = unsafe {
            eglCreateContext(display, config, EGL_NO_CONTEXT, context_attributes.as_ptr())
        };
        if context == EGL_NO_CONTEXT {
            // SAFETY: eglGetError reports the preceding EGL failure.
            let error = unsafe { eglGetError() };
            // SAFETY: surface was created above and is owned here.
            unsafe {
                eglDestroySurface(display, surface);
                eglTerminate(display);
            }
            return Err(EglContextError::ContextCreation(error));
        }

        // SAFETY: all handles are live and belong to the same EGL display.
        if unsafe { eglMakeCurrent(display, surface, surface, context) } == EGL_FALSE {
            // SAFETY: eglGetError reports the preceding EGL failure.
            let error = unsafe { eglGetError() };
            // SAFETY: context and surface were created above and are owned here.
            unsafe {
                eglDestroyContext(display, context);
                eglDestroySurface(display, surface);
                eglTerminate(display);
            }
            return Err(EglContextError::MakeCurrent(error));
        }

        Ok(Self {
            display,
            surface,
            context,
            config,
            window,
            size,
            version: (major, minor),
        })
    }

    /// Presents the current back buffer to the native window.
    pub(crate) fn swap_buffers(&self) -> Result<(), EglContextError> {
        // SAFETY: this context owns a live display and window surface.
        if unsafe { eglSwapBuffers(self.display, self.surface) } == EGL_FALSE {
            // SAFETY: eglGetError reports the preceding EGL failure.
            return Err(EglContextError::BufferSwap(unsafe { eglGetError() }));
        }
        Ok(())
    }

    /// Replaces the native window surface while retaining the EGL display and context.
    ///
    /// The replacement surface is created and made current before the old
    /// surface or window reference is released. If creation or binding fails,
    /// the existing surface remains owned by this context.
    pub(crate) fn replace_window(
        &mut self,
        window: NativeWindow,
    ) -> Result<RenderSize, EglContextError> {
        let size = window.size()?;
        // SAFETY: the display and config are owned by this context; the
        // replacement window owns a live NDK reference for the new surface.
        let surface = unsafe {
            eglCreateWindowSurface(
                self.display,
                self.config,
                window.as_ptr().cast(),
                ptr::null(),
            )
        };
        if surface == EGL_NO_SURFACE {
            // SAFETY: eglGetError reports the preceding EGL failure.
            return Err(EglContextError::SurfaceCreation(unsafe { eglGetError() }));
        }

        // SAFETY: the new surface and retained context belong to this display.
        if unsafe { eglMakeCurrent(self.display, surface, surface, self.context) } == EGL_FALSE {
            // SAFETY: eglGetError reports the preceding EGL failure.
            let error = unsafe { eglGetError() };
            // SAFETY: the replacement surface was created by this method.
            unsafe { eglDestroySurface(self.display, surface) };
            return Err(EglContextError::MakeCurrent(error));
        }

        // SAFETY: the new surface is current; the old surface is no longer
        // current and remains owned by this context until this point.
        unsafe { eglDestroySurface(self.display, self.surface) };
        self.surface = surface;
        self.window = window;
        self.size = size;
        Ok(size)
    }

    /// Refreshes the cached dimensions from the retained native window.
    pub(crate) fn refresh_size(&mut self) -> Result<RenderSize, EglContextError> {
        let size = self.window.size()?;
        self.size = size;
        Ok(size)
    }

    /// Returns the attached window size in physical pixels.
    #[must_use]
    pub const fn size(&self) -> RenderSize {
        self.size
    }

    /// Returns the EGL major and minor version initialized by Android.
    #[must_use]
    pub const fn egl_version(&self) -> (i32, i32) {
        self.version
    }

    /// Returns the retained native-window reference.
    #[must_use]
    pub const fn window(&self) -> &NativeWindow {
        &self.window
    }
}

impl Drop for EglContext {
    fn drop(&mut self) {
        // SAFETY: all handles were created by this value and are still live.
        // Teardown stays on the render thread because the value is !Send.
        unsafe {
            eglMakeCurrent(self.display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
            eglDestroyContext(self.display, self.context);
            eglDestroySurface(self.display, self.surface);
            eglTerminate(self.display);
        }
    }
}

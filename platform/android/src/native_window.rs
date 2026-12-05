//! Ownership boundary for Android native windows used by the EGL backend.
//!
//! The host retains ownership of its NativeActivity window. This wrapper
//! acquires one additional NDK reference and releases it exactly once.

use std::marker::PhantomData;
use std::ptr::NonNull;
use std::rc::Rc;

use katang_render::RenderSize;

/// Errors returned while acquiring or inspecting an Android native window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeWindowError {
    /// The host supplied a null native-window pointer.
    NullWindow,
    /// Android reported zero or negative physical-pixel dimensions.
    InvalidDimensions,
    /// A native-window dimension could not be represented by KATANG.
    DimensionsOutOfRange,
}

impl std::fmt::Display for NativeWindowError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NullWindow => formatter.write_str("Android native window is null"),
            Self::InvalidDimensions => {
                formatter.write_str("Android native window has invalid dimensions")
            }
            Self::DimensionsOutOfRange => {
                formatter.write_str("Android native window dimensions are out of range")
            }
        }
    }
}

impl std::error::Error for NativeWindowError {}

/// An acquired Android native-window reference.
///
/// This value is deliberately bound to the thread that creates it. EGL
/// surface operations will use it on the same render thread.
pub struct NativeWindow {
    raw: NonNull<ndk_sys::ANativeWindow>,
    _thread_bound: PhantomData<Rc<()>>,
}

impl NativeWindow {
    /// Acquires an additional reference to a host-owned native window.
    ///
    /// # Safety
    ///
    /// 'raw' must be a live pointer supplied by Android for the duration of
    /// this call. The host must retain its own reference until this function
    /// has acquired the additional NDK reference.
    pub unsafe fn acquire(raw: *mut ndk_sys::ANativeWindow) -> Result<Self, NativeWindowError> {
        let raw = NonNull::new(raw).ok_or(NativeWindowError::NullWindow)?;
        // SAFETY: the caller guarantees a live ANativeWindow pointer. The NDK
        // increments its reference count, which this wrapper releases on Drop.
        unsafe { ndk_sys::ANativeWindow_acquire(raw.as_ptr()) };
        Ok(Self {
            raw,
            _thread_bound: PhantomData,
        })
    }

    /// Returns the physical pixel dimensions reported by Android.
    pub fn size(&self) -> Result<RenderSize, NativeWindowError> {
        // SAFETY: self owns a live ANativeWindow reference.
        let width = unsafe { ndk_sys::ANativeWindow_getWidth(self.raw.as_ptr()) };
        // SAFETY: self owns a live ANativeWindow reference.
        let height = unsafe { ndk_sys::ANativeWindow_getHeight(self.raw.as_ptr()) };
        if width <= 0 || height <= 0 {
            return Err(NativeWindowError::InvalidDimensions);
        }
        let width = u32::try_from(width).map_err(|_| NativeWindowError::DimensionsOutOfRange)?;
        let height =
            u32::try_from(height).map_err(|_| NativeWindowError::DimensionsOutOfRange)?;
        Ok(RenderSize::new(width, height))
    }

    /// Returns the borrowed raw pointer for EGL surface creation.
    ///
    /// The pointer must not outlive this wrapper. Callers must not release it.
    pub(crate) const fn as_ptr(&self) -> *mut ndk_sys::ANativeWindow {
        self.raw.as_ptr()
    }
}

impl Drop for NativeWindow {
    fn drop(&mut self) {
        // SAFETY: acquire() created exactly one owned NDK reference.
        unsafe { ndk_sys::ANativeWindow_release(self.raw.as_ptr()) };
    }
}

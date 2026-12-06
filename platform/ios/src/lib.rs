#![deny(unsafe_op_in_unsafe_fn)]
#![deny(missing_docs)]
//! Rust-native iOS CADisplayLink integration for KATANG's platform-neutral runtime.
//!
//! Objective-C runtime interaction is implemented in Rust through the objc2
//! bindings. All platform-specific unsafe code remains confined to this crate.

/// Validated render-command preparation for the iOS Metal backend.
pub mod metal;

/// Native Metal device and command-queue ownership for iOS.
pub mod metal_context;

/// Runtime-compiled Metal shader library and render pipeline for iOS.
pub mod metal_pipeline;

/// Drawable-backed Metal render-pass and encoder creation.
pub mod metal_encoder;

/// Bounded offscreen textures for Metal compositing.
pub mod metal_targets;

/// Synchronous GPU texture readback and pixel comparison for Metal validation.
pub mod metal_readback;

/// Reusable on-device fixtures for Metal/CPU compositing parity validation.
#[cfg(target_os = "ios")]
pub mod metal_fixture_runner;

/// Host-owned CAMetalLayer attachment for the iOS Metal backend.
pub mod metal_surface;

/// Metal render-encoder completion and drawable submission for iOS.
pub mod metal_submission;

use std::fmt;

/// Errors returned by the iOS display-link adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameAdapterError {
    /// The adapter was created or used outside the iOS main thread.
    WrongThread,
    /// Core Animation supplied an invalid or out-of-range timestamp.
    InvalidTimestamp,
    /// The shared runtime rejected a frame timestamp.
    Runtime(katang_runtime::RuntimeError),
    /// The adapter state mutex was poisoned.
    StatePoisoned,
}

impl fmt::Display for FrameAdapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongThread => formatter.write_str("iOS frame adapter requires the main thread"),
            Self::InvalidTimestamp => {
                formatter.write_str("CADisplayLink supplied an invalid timestamp")
            }
            Self::Runtime(error) => fmt::Display::fmt(error, formatter),
            Self::StatePoisoned => formatter.write_str("iOS frame adapter state is poisoned"),
        }
    }
}

impl std::error::Error for FrameAdapterError {}

/// Converts Core Animation's monotonic seconds value to nanoseconds.
///
/// Rejects negative, non-finite, and out-of-range values instead of silently
/// saturating or wrapping the timestamp.
pub fn timestamp_to_nanos(seconds: f64) -> Result<u64, FrameAdapterError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(FrameAdapterError::InvalidTimestamp);
    }

    let nanoseconds = seconds * 1_000_000_000.0;
    if !nanoseconds.is_finite() || nanoseconds >= u64::MAX as f64 {
        return Err(FrameAdapterError::InvalidTimestamp);
    }

    Ok(nanoseconds.round() as u64)
}

#[cfg(target_os = "ios")]
mod ios {
    use super::*;
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::marker::PhantomData;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::rc::Rc;
    use std::sync::Mutex;

    use katang_render::FrameTimestamp;
    use katang_runtime::{FrameCallback, NativeRuntime, RuntimeState};
    use objc2::rc::Retained;
    use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass};
    use objc2_foundation::{NSObject, NSRunLoop, NSRunLoopCommonModes, NSThread};
    use objc2_quartz_core::CADisplayLink;

    type NativeFrameCallback = unsafe extern "C" fn(f64, *mut c_void) -> i32;

    struct TargetIvars {
        callback: Cell<Option<NativeFrameCallback>>,
        context: Cell<*mut c_void>,
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[ivars = TargetIvars]
        struct DisplayLinkTarget;

        impl DisplayLinkTarget {
            #[unsafe(method(displayLinkDidFire:))]
            fn display_link_did_fire(&self, sender: &CADisplayLink) {
                let Some(callback) = self.ivars().callback.get() else {
                    sender.setPaused(true);
                    return;
                };

                // SAFETY: The adapter keeps the callback context alive until
                // this target is cleared and the display link is invalidated.
                let keep_running = unsafe {
                    callback(sender.targetTimestamp(), self.ivars().context.get())
                };
                sender.setPaused(keep_running == 0);
            }
        }
    );

    impl DisplayLinkTarget {
        fn new(callback: NativeFrameCallback, context: *mut c_void) -> Retained<Self> {
            let allocated = Self::alloc().set_ivars(TargetIvars {
                callback: Cell::new(Some(callback)),
                context: Cell::new(context),
            });

            // SAFETY: NSObject is the declared superclass and init is its
            // designated initializer for this plain target object.
            unsafe { msg_send![super(allocated), init] }
        }
    }

    struct NativeDisplayLink {
        target: Retained<DisplayLinkTarget>,
        link: Retained<CADisplayLink>,
    }

    impl NativeDisplayLink {
        fn new(
            callback: NativeFrameCallback,
            context: *mut c_void,
        ) -> Result<Self, FrameAdapterError> {
            if !NSThread::isMainThread_class() {
                return Err(FrameAdapterError::WrongThread);
            }

            let target = DisplayLinkTarget::new(callback, context);
            let link = unsafe {
                // SAFETY: target implements the exact selector and parameter
                // signature registered below.
                CADisplayLink::displayLinkWithTarget_selector(
                    target.as_ref(),
                    sel!(displayLinkDidFire:),
                )
            };
            let run_loop = NSRunLoop::mainRunLoop();

            // SAFETY: This method is called only on the main thread, and
            // Foundation exposes this process-wide run-loop mode as a valid
            // static constant.
            let common_modes = unsafe { NSRunLoopCommonModes };
            // SAFETY: The display link and run loop are valid retained objects.
            unsafe { link.addToRunLoop_forMode(&run_loop, common_modes) };
            link.setPaused(true);

            Ok(Self { target, link })
        }

        fn set_paused(&self, paused: bool) {
            self.link.setPaused(paused);
        }

        fn invalidate(&self) {
            self.target.ivars().callback.set(None);
            self.target.ivars().context.set(std::ptr::null_mut());
            self.link.invalidate();
        }
    }

    struct AdapterState<C> {
        runtime: NativeRuntime<C>,
        last_error: Option<FrameAdapterError>,
    }

    /// Drives a KATANG runtime from Apple's main-run-loop CADisplayLink.
    ///
    /// Create, operate, and drop this adapter on the iOS main thread. It is
    /// intentionally neither Send nor Sync. The host remains responsible for
    /// mapping application lifecycle events to the lifecycle methods below.
    pub struct IosFrameAdapter<C> {
        native: NativeDisplayLink,
        state: Box<Mutex<AdapterState<C>>>,
        invalidated: bool,
        _main_thread: PhantomData<Rc<()>>,
    }

    impl<C> IosFrameAdapter<C>
    where
        C: FrameCallback + 'static,
    {
        /// Creates a paused display link on the iOS main run loop.
        pub fn new(callback: C) -> Result<Self, FrameAdapterError> {
            let mut state = Box::new(Mutex::new(AdapterState {
                runtime: NativeRuntime::new(callback),
                last_error: None,
            }));
            let context = (&mut *state as *mut Mutex<AdapterState<C>>).cast::<c_void>();
            let native = NativeDisplayLink::new(dispatch_frame::<C>, context)?;

            Ok(Self {
                native,
                state,
                invalidated: false,
                _main_thread: PhantomData,
            })
        }

        /// Returns the current runtime lifecycle state.
        pub fn state(&self) -> Result<RuntimeState, FrameAdapterError> {
            self.state
                .lock()
                .map(|state| state.runtime.state())
                .map_err(|_| FrameAdapterError::StatePoisoned)
        }

        /// Starts the runtime and enables display-link callbacks.
        pub fn start(&mut self) -> Result<(), FrameAdapterError> {
            self.update(|runtime| runtime.start(), false).map(|_| ())
        }

        /// Suspends the runtime and pauses display-link callbacks.
        pub fn suspend(&mut self) -> Result<(), FrameAdapterError> {
            self.update(|runtime| runtime.suspend(), false).map(|_| ())
        }

        /// Resumes the runtime with a fresh zero-delta frame.
        pub fn resume(&mut self) -> Result<(), FrameAdapterError> {
            self.update(|runtime| runtime.resume(), false).map(|_| ())
        }

        /// Permanently stops the runtime and invalidates the display link.
        pub fn stop(&mut self) -> Result<(), FrameAdapterError> {
            self.update(|runtime| runtime.stop(), false)?;
            if !self.invalidated {
                self.native.invalidate();
                self.invalidated = true;
            }
            Ok(())
        }

        /// Requests a frame after adding work while the runtime is running.
        pub fn request_frame(&mut self) -> Result<(), FrameAdapterError> {
            self.update(NativeRuntime::request_frame, false).map(|_| ())
        }

        /// Provides controlled mutable access to the platform-neutral runtime.
        ///
        /// Requests one wake-up frame after the operation when the runtime is
        /// running. The callback decides whether subsequent frames are needed.
        pub fn with_runtime_mut<R>(
            &mut self,
            operation: impl FnOnce(&mut NativeRuntime<C>) -> R,
        ) -> Result<R, FrameAdapterError> {
            self.update(operation, true)
        }

        /// Takes the most recent timestamp or runtime error, if any.
        pub fn take_error(&mut self) -> Result<Option<FrameAdapterError>, FrameAdapterError> {
            self.state
                .lock()
                .map(|mut state| state.last_error.take())
                .map_err(|_| FrameAdapterError::StatePoisoned)
        }

        fn update<R>(
            &mut self,
            operation: impl FnOnce(&mut NativeRuntime<C>) -> R,
            wake_after_operation: bool,
        ) -> Result<R, FrameAdapterError> {
            let (result, requested) = {
                let mut state = self
                    .state
                    .lock()
                    .map_err(|_| FrameAdapterError::StatePoisoned)?;
                let result = operation(&mut state.runtime);
                if wake_after_operation {
                    state.runtime.request_frame();
                }
                (result, state.runtime.frame_requested())
            };

            if !self.invalidated {
                self.native.set_paused(!requested);
            }

            Ok(result)
        }
    }

    impl<C> Drop for IosFrameAdapter<C> {
        fn drop(&mut self) {
            if !self.invalidated {
                self.native.invalidate();
                self.invalidated = true;
            }
        }
    }

    unsafe extern "C" fn dispatch_frame<C: FrameCallback + 'static>(
        timestamp_seconds: f64,
        context: *mut c_void,
    ) -> i32 {
        if context.is_null() {
            return 0;
        }

        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: context points to the stable boxed mutex allocated in
            // IosFrameAdapter::new; it remains alive until Drop invalidates
            // the display link on the main run loop.
            let state = unsafe { &*context.cast::<Mutex<AdapterState<C>>>() };
            let mut state = match state.lock() {
                Ok(state) => state,
                Err(poisoned) => {
                    let mut state = poisoned.into_inner();
                    state.last_error = Some(FrameAdapterError::StatePoisoned);
                    return 0;
                }
            };

            let timestamp = match timestamp_to_nanos(timestamp_seconds) {
                Ok(timestamp) => timestamp,
                Err(error) => {
                    state.last_error = Some(error);
                    return i32::from(state.runtime.frame_requested());
                }
            };

            match state
                .runtime
                .on_frame(FrameTimestamp::from_nanos(timestamp))
            {
                Ok(requested) => i32::from(requested),
                Err(error) => {
                    state.last_error = Some(FrameAdapterError::Runtime(error));
                    i32::from(state.runtime.frame_requested())
                }
            }
        }));

        result.unwrap_or(0)
    }
}

#[cfg(target_os = "ios")]
pub use ios::IosFrameAdapter;

#[cfg(test)]
mod tests {
    use super::{timestamp_to_nanos, FrameAdapterError};

    #[test]
    fn converts_monotonic_seconds_to_nanoseconds() {
        assert_eq!(timestamp_to_nanos(0.0), Ok(0));
        assert_eq!(timestamp_to_nanos(1.25), Ok(1_250_000_000));
        assert_eq!(timestamp_to_nanos(0.000_000_001), Ok(1));
    }

    #[test]
    fn rejects_negative_and_non_finite_timestamps() {
        assert_eq!(
            timestamp_to_nanos(-0.1),
            Err(FrameAdapterError::InvalidTimestamp)
        );
        assert_eq!(
            timestamp_to_nanos(f64::NAN),
            Err(FrameAdapterError::InvalidTimestamp)
        );
        assert_eq!(
            timestamp_to_nanos(f64::INFINITY),
            Err(FrameAdapterError::InvalidTimestamp)
        );
        assert_eq!(
            timestamp_to_nanos(f64::NEG_INFINITY),
            Err(FrameAdapterError::InvalidTimestamp)
        );
    }

    #[test]
    fn rejects_timestamps_outside_u64_nanosecond_range() {
        assert_eq!(
            timestamp_to_nanos(u64::MAX as f64 / 1_000_000_000.0),
            Err(FrameAdapterError::InvalidTimestamp)
        );
    }
}

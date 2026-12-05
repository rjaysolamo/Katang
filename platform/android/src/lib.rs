#![deny(unsafe_op_in_unsafe_fn)]
#![deny(missing_docs)]
//! Android's 64-bit Choreographer callback boundary for KATANG.
//!
//! This crate is deliberately outside the shared KATANG workspace. Its NDK
//! calls and C callback trampoline are the only unsafe boundary.

mod render_validation;
mod render_parity;
mod renderer_lifecycle;

pub use render_parity::{
    compare_to_cpu, standard_parity_cases, ParityCase, ParityError, ParityReport, ParityResult,
};

pub use renderer_lifecycle::{
    RendererLifecycle, RendererLifecycleError, RendererState, SubmissionId,
};

#[cfg(target_os = "android")]
mod native_window;

#[cfg(target_os = "android")]
pub use native_window::{NativeWindow, NativeWindowError};

#[cfg(target_os = "android")]
mod egl_context;

#[cfg(target_os = "android")]
pub use egl_context::{EglContext, EglContextError};

#[cfg(target_os = "android")]
mod gles_renderer;

#[cfg(target_os = "android")]
mod gles_frame;

#[cfg(target_os = "android")]
mod gles_readback;

#[cfg(target_os = "android")]
pub use gles_readback::GlesReadbackError;

#[cfg(target_os = "android")]
pub use gles_frame::GlesParityError;

#[cfg(target_os = "android")]
pub use gles_renderer::{GlesRenderer, GlesRendererError};

#[cfg(target_os = "android")]
mod android {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::marker::PhantomData;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::ptr::NonNull;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};

    use katang_render::FrameTimestamp;
    use katang_runtime::{FrameCallback, NativeRuntime, RuntimeError, RuntimeState};

    type Callback = Box<dyn FnOnce(i64) + Send + 'static>;

    static NEXT_CALLBACK_ID: AtomicUsize = AtomicUsize::new(1);
    static CALLBACKS: OnceLock<Mutex<HashMap<usize, Callback>>> = OnceLock::new();

    fn callbacks() -> &'static Mutex<HashMap<usize, Callback>> {
        CALLBACKS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn post_callback(
        choreographer: usize,
        callback: impl FnOnce(i64) + Send + 'static,
    ) -> Result<FrameCallbackId, ChoreographerError> {
        let mut id = NEXT_CALLBACK_ID.load(Ordering::Relaxed);
        let id = loop {
            let next = id
                .checked_add(1)
                .ok_or(ChoreographerError::CallbackIdsExhausted)?;
            match NEXT_CALLBACK_ID.compare_exchange_weak(
                id,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break id,
                Err(actual) => id = actual,
            }
        };
        let raw = choreographer as *mut ndk_sys::AChoreographer;
        let raw = NonNull::new(raw).ok_or(ChoreographerError::Unavailable)?;

        callbacks()
            .lock()
            .map_err(|_| ChoreographerError::RegistryPoisoned)?
            .insert(id, Box::new(callback));

        // The integer is an opaque token only. The callback trampoline
        // converts it back to an integer and never dereferences it.
        let data = id as *mut c_void;

        // SAFETY: the pointer was obtained from AChoreographer_getInstance on
        // the current Looper thread. The callback uses a registry token rather
        // than a borrowed pointer, and Android dispatches it as a one-shot.
        unsafe {
            ndk_sys::AChoreographer_postFrameCallback64(raw.as_ptr(), Some(dispatch_frame), data);
        }

        Ok(FrameCallbackId(id))
    }

    fn cancel_callback(id: FrameCallbackId) -> Result<bool, ChoreographerError> {
        let removed = callbacks()
            .lock()
            .map_err(|_| ChoreographerError::RegistryPoisoned)?
            .remove(&id.0)
            .is_some();
        Ok(removed)
    }

    /// An opaque identifier for one posted frame callback.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct FrameCallbackId(usize);

    /// Errors returned by the Android Choreographer adapter.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ChoreographerError {
        /// Android did not provide a Choreographer for the current thread.
        Unavailable,
        /// The callback identifier space was exhausted.
        CallbackIdsExhausted,
        /// The callback registry mutex was poisoned.
        RegistryPoisoned,
    }

    impl std::fmt::Display for ChoreographerError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Unavailable => {
                    formatter.write_str("Choreographer is unavailable on this thread")
                }
                Self::CallbackIdsExhausted => {
                    formatter.write_str("frame callback identifiers exhausted")
                }
                Self::RegistryPoisoned => {
                    formatter.write_str("frame callback registry is poisoned")
                }
            }
        }
    }

    impl std::error::Error for ChoreographerError {}

    /// A thread-bound handle to Android's native Choreographer.
    ///
    /// Construct this on the Android Looper thread. Keep using it on that
    /// same thread; it is intentionally neither Send nor Sync.
    pub struct Choreographer {
        raw: NonNull<ndk_sys::AChoreographer>,
        _thread_bound: PhantomData<Rc<()>>,
    }

    impl Choreographer {
        /// Obtains the Choreographer associated with the current Looper thread.
        ///
        /// Android API level 24 or later is required for this lookup. The
        /// 64-bit callback used by this adapter requires API level 29 or later.
        pub fn current_thread() -> Result<Self, ChoreographerError> {
            // SAFETY: Android documents this function for calls from a thread
            // with an attached ALooper. The caller must satisfy that contract.
            let raw = unsafe { ndk_sys::AChoreographer_getInstance() };
            let raw = NonNull::new(raw).ok_or(ChoreographerError::Unavailable)?;
            Ok(Self {
                raw,
                _thread_bound: PhantomData,
            })
        }

        /// Posts one callback for the next display frame.
        ///
        /// The callback receives Android's signed 64-bit frame timestamp in
        /// nanoseconds from the CLOCK_MONOTONIC time base. It executes on the
        /// Choreographer thread and must not block that thread.
        pub fn post_frame_callback(
            &self,
            callback: impl FnOnce(i64) + Send + 'static,
        ) -> Result<FrameCallbackId, ChoreographerError> {
            post_callback(self.raw.as_ptr() as usize, callback)
        }

        /// Invalidates a previously posted callback.
        ///
        /// Android has no native cancellation API for an already-posted
        /// callback. This removes its dispatch token, making a late callback
        /// a no-op. Returns true if the token was still pending.
        pub fn cancel(&self, id: FrameCallbackId) -> Result<bool, ChoreographerError> {
            cancel_callback(id)
        }
    }

    /// Errors reported by the runtime-connected Android frame adapter.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FrameAdapterError {
        /// The Choreographer callback boundary failed.
        Choreographer(ChoreographerError),
        /// The shared runtime rejected a frame timestamp.
        Runtime(RuntimeError),
        /// Android supplied a negative timestamp, which cannot be represented
        /// by KATANG's unsigned monotonic timestamp type.
        NegativeTimestamp,
        /// The adapter state mutex was poisoned.
        StatePoisoned,
    }

    impl std::fmt::Display for FrameAdapterError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Choreographer(error) => std::fmt::Display::fmt(error, formatter),
                Self::Runtime(error) => std::fmt::Display::fmt(error, formatter),
                Self::NegativeTimestamp => {
                    formatter.write_str("Android supplied a negative frame timestamp")
                }
                Self::StatePoisoned => {
                    formatter.write_str("Android frame adapter state is poisoned")
                }
            }
        }
    }

    impl std::error::Error for FrameAdapterError {}

    impl From<ChoreographerError> for FrameAdapterError {
        fn from(error: ChoreographerError) -> Self {
            Self::Choreographer(error)
        }
    }

    struct AdapterState<C> {
        runtime: NativeRuntime<C>,
        pending: Option<FrameCallbackId>,
        last_error: Option<FrameAdapterError>,
    }

    /// Connects Android Choreographer callbacks to KATANG's native runtime.
    ///
    /// Create and operate this adapter on the Android Looper thread. The
    /// callback type must be Send because runtime state is shared with the
    /// one-shot callback registry. Lifecycle and frame delivery remain
    /// serialized by Android's Choreographer thread.
    pub struct AndroidFrameAdapter<C> {
        choreographer: Choreographer,
        state: Arc<Mutex<AdapterState<C>>>,
    }

    impl<C> AndroidFrameAdapter<C>
    where
        C: FrameCallback + Send + 'static,
    {
        /// Creates an idle adapter on the current Android Looper thread.
        pub fn new(callback: C) -> Result<Self, FrameAdapterError> {
            let choreographer = Choreographer::current_thread()?;
            Ok(Self {
                choreographer,
                state: Arc::new(Mutex::new(AdapterState {
                    runtime: NativeRuntime::new(callback),
                    pending: None,
                    last_error: None,
                })),
            })
        }

        /// Returns the current runtime lifecycle state.
        pub fn state(&self) -> Result<RuntimeState, FrameAdapterError> {
            self.state
                .lock()
                .map(|state| state.runtime.state())
                .map_err(|_| FrameAdapterError::StatePoisoned)
        }

        /// Starts the runtime and posts its first frame when requested.
        pub fn start(&mut self) -> Result<(), FrameAdapterError> {
            self.state
                .lock()
                .map_err(|_| FrameAdapterError::StatePoisoned)?
                .runtime
                .start();
            self.schedule()
        }

        /// Suspends the runtime and invalidates its outstanding callback.
        pub fn suspend(&mut self) -> Result<(), FrameAdapterError> {
            let pending = {
                let mut state = self
                    .state
                    .lock()
                    .map_err(|_| FrameAdapterError::StatePoisoned)?;
                state.runtime.suspend();
                state.pending.take()
            };
            if let Some(id) = pending {
                cancel_callback(id)?;
            }
            Ok(())
        }

        /// Resumes the runtime and requests a fresh frame with zero delta.
        pub fn resume(&mut self) -> Result<(), FrameAdapterError> {
            self.state
                .lock()
                .map_err(|_| FrameAdapterError::StatePoisoned)?
                .runtime
                .resume();
            self.schedule()
        }

        /// Permanently stops the runtime and invalidates its outstanding callback.
        pub fn stop(&mut self) -> Result<(), FrameAdapterError> {
            let pending = {
                let mut state = self
                    .state
                    .lock()
                    .map_err(|_| FrameAdapterError::StatePoisoned)?;
                state.runtime.stop();
                state.pending.take()
            };
            if let Some(id) = pending {
                cancel_callback(id)?;
            }
            Ok(())
        }

        /// Requests a frame after the application adds work while running.
        pub fn request_frame(&mut self) -> Result<(), FrameAdapterError> {
            self.state
                .lock()
                .map_err(|_| FrameAdapterError::StatePoisoned)?
                .runtime
                .request_frame();
            self.schedule()
        }

        /// Provides controlled mutable access to the shared runtime.
        ///
        /// Use this to add or start scheduled animations. If the operation
        /// creates frame demand, the adapter posts one callback afterwards.
        pub fn with_runtime_mut<R>(
            &mut self,
            operation: impl FnOnce(&mut NativeRuntime<C>) -> R,
        ) -> Result<R, FrameAdapterError> {
            let result = {
                let mut state = self
                    .state
                    .lock()
                    .map_err(|_| FrameAdapterError::StatePoisoned)?;
                let result = operation(&mut state.runtime);
                state.runtime.request_frame();
                result
            };
            self.schedule()?;
            Ok(result)
        }

        /// Takes the most recent frame or scheduling error, if any.
        pub fn take_error(&mut self) -> Result<Option<FrameAdapterError>, FrameAdapterError> {
            self.state
                .lock()
                .map(|mut state| state.last_error.take())
                .map_err(|_| FrameAdapterError::StatePoisoned)
        }

        fn schedule(&self) -> Result<(), FrameAdapterError> {
            schedule_next(&self.state, self.choreographer.raw.as_ptr() as usize)
        }
    }

    impl<C> Drop for AndroidFrameAdapter<C> {
        fn drop(&mut self) {
            let pending = self
                .state
                .lock()
                .ok()
                .and_then(|mut state| state.pending.take());
            if let Some(id) = pending {
                let _ = cancel_callback(id);
            }
        }
    }

    fn schedule_next<C>(
        shared: &Arc<Mutex<AdapterState<C>>>,
        choreographer: usize,
    ) -> Result<(), FrameAdapterError>
    where
        C: FrameCallback + Send + 'static,
    {
        let should_schedule = {
            let state = shared
                .lock()
                .map_err(|_| FrameAdapterError::StatePoisoned)?;
            state.pending.is_none() && state.runtime.frame_requested()
        };
        if !should_schedule {
            return Ok(());
        }

        let weak = Arc::downgrade(shared);
        let id = post_callback(choreographer, move |frame_time_nanos| {
            let Some(shared) = weak.upgrade() else {
                return;
            };
            let should_continue = match shared.lock() {
                Ok(mut state) => {
                    state.pending = None;
                    match u64::try_from(frame_time_nanos) {
                        Ok(timestamp) => match state
                            .runtime
                            .on_frame(FrameTimestamp::from_nanos(timestamp))
                        {
                            Ok(requested) => requested,
                            Err(error) => {
                                state.last_error = Some(FrameAdapterError::Runtime(error));
                                state.runtime.frame_requested()
                            }
                        },
                        Err(_) => {
                            state.last_error = Some(FrameAdapterError::NegativeTimestamp);
                            state.runtime.frame_requested()
                        }
                    }
                }
                Err(_) => false,
            };

            if should_continue {
                if let Err(error) = schedule_next(&shared, choreographer) {
                    if let Ok(mut state) = shared.lock() {
                        state.last_error = Some(error);
                    }
                }
            }
        })?;

        let mut state = shared
            .lock()
            .map_err(|_| FrameAdapterError::StatePoisoned)?;
        if state.pending.is_none() && state.runtime.frame_requested() {
            state.pending = Some(id);
        } else {
            drop(state);
            cancel_callback(id)?;
        }
        Ok(())
    }

    unsafe extern "C" fn dispatch_frame(frame_time_nanos: i64, data: *mut c_void) {
        let id = data as usize;
        let callback = match callbacks().lock() {
            Ok(mut registry) => registry.remove(&id),
            Err(_) => None,
        };

        if let Some(callback) = callback {
            // A Rust panic must never unwind across Android's C callback ABI.
            drop(catch_unwind(AssertUnwindSafe(|| {
                callback(frame_time_nanos)
            })));
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{
    AndroidFrameAdapter, Choreographer, ChoreographerError, FrameAdapterError, FrameCallbackId,
};

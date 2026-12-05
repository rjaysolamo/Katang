#![deny(unsafe_op_in_unsafe_fn)]
#![deny(missing_docs)]
//! Android's 64-bit Choreographer callback boundary for KATANG.
//!
//! This crate is deliberately outside the shared KATANG workspace. The only
//! unsafe operations are the NDK calls and the C callback boundary below.

#[cfg(target_os = "android")]
mod android {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::marker::PhantomData;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::ptr::NonNull;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, OnceLock};

    type Callback = Box<dyn FnOnce(i64) + Send + 'static>;

    static NEXT_CALLBACK_ID: AtomicUsize = AtomicUsize::new(1);
    static CALLBACKS: OnceLock<Mutex<HashMap<usize, Callback>>> = OnceLock::new();

    fn callbacks() -> &'static Mutex<HashMap<usize, Callback>> {
        CALLBACKS.get_or_init(|| Mutex::new(HashMap::new()))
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
                Self::Unavailable => formatter.write_str("Choreographer is unavailable on this thread"),
                Self::CallbackIdsExhausted => formatter.write_str("frame callback identifiers exhausted"),
                Self::RegistryPoisoned => formatter.write_str("frame callback registry is poisoned"),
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
        /// nanoseconds from the CLOCK_MONOTONIC time base. The callback is
        /// invoked on the Choreographer thread. It must not block that thread.
        ///
        /// The returned identifier can be passed to Self::cancel. Android
        /// has no native cancellation API for an already-posted callback, so
        /// cancellation removes its dispatch token; a late native callback
        /// then becomes a no-op.
        pub fn post_frame_callback(
            &self,
            callback: impl FnOnce(i64) + Send + 'static,
        ) -> Result<FrameCallbackId, ChoreographerError> {
            let id = NEXT_CALLBACK_ID
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                    current.checked_add(1)
                })
                .map_err(|_| ChoreographerError::CallbackIdsExhausted)?;

            callbacks()
                .lock()
                .map_err(|_| ChoreographerError::RegistryPoisoned)?
                .insert(id, Box::new(callback));

            // The integer is an opaque token only. The callback trampoline
            // converts it back to an integer and never dereferences it.
            let data = id as *mut c_void;

            // SAFETY: raw came from AChoreographer_getInstance on this
            // Looper thread. The callback uses a process-owned registry token
            // rather than a borrowed pointer, and the NDK invokes it once.
            unsafe {
                ndk_sys::AChoreographer_postFrameCallback64(
                    self.raw.as_ptr(),
                    Some(dispatch_frame),
                    data,
                );
            }

            Ok(FrameCallbackId(id))
        }

        /// Invalidates a previously posted callback.
        ///
        /// Returns true when the callback was still pending in the dispatch
        /// registry. The native callback may still be delivered, but it will
        /// not invoke the user closure after successful invalidation.
        pub fn cancel(&self, id: FrameCallbackId) -> Result<bool, ChoreographerError> {
            let removed = callbacks()
                .lock()
                .map_err(|_| ChoreographerError::RegistryPoisoned)?
                .remove(&id.0)
                .is_some();
            Ok(removed)
        }
    }

    unsafe extern "C" fn dispatch_frame(frame_time_nanos: i64, data: *mut c_void) {
        let id = data as usize;
        let callback = match callbacks().lock() {
            Ok(mut registry) => registry.remove(&id),
            Err(_) => None,
        };

        if let Some(callback) = callback {
            // A Rust panic must never unwind across Android's C callback ABI.
            let _ = catch_unwind(AssertUnwindSafe(|| callback(frame_time_nanos)));
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{Choreographer, ChoreographerError, FrameCallbackId};

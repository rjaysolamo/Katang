#![forbid(unsafe_code)]
//! Platform-neutral runtime lifecycle and monotonic frame-clock coordination.

use katang_core::AnimationDriver;
use katang_render::FrameTimestamp;
use katang_scheduler::{AnimationHandle, Scheduler};

/// The lifecycle state of a host-driven runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeState {
    /// Runtime has not been started.
    Idle,
    /// Runtime is accepting frame callbacks.
    Running,
    /// Runtime is suspended, usually because the host is backgrounded.
    Suspended,
    /// Runtime has been permanently stopped.
    Stopped,
}

/// Time information for one accepted host frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameStep {
    /// Timestamp supplied by the host.
    pub timestamp: FrameTimestamp,
    /// Time since the previous accepted frame, or zero for the first frame.
    pub delta_nanos: u64,
}

/// Errors returned when a host frame violates the runtime contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeError {
    /// A frame timestamp moved backwards.
    NonMonotonicTimestamp,
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonMonotonicTimestamp => {
                formatter.write_str("host frame timestamp must be monotonic")
            }
        }
    }
}

impl std::error::Error for RuntimeError {}

/// Receives accepted frame steps from the platform-neutral runtime.
pub trait FrameCallback {
    /// Processes one frame and returns true when another frame is required.
    fn on_frame(&mut self, step: FrameStep) -> bool;
}

/// Connects the animation scheduler to the host-driven runtime callback.
#[derive(Debug)]
pub struct ScheduledRuntime<T, F>
where
    T: AnimationDriver,
    F: FnMut(&AnimationHandle, T::Frame),
{
    scheduler: Scheduler<T>,
    on_sample: F,
}

impl<T, F> ScheduledRuntime<T, F>
where
    T: AnimationDriver,
    F: FnMut(&AnimationHandle, T::Frame),
{
    /// Creates an empty scheduled runtime with a frame-sample callback.
    #[must_use]
    pub fn new(on_sample: F) -> Self {
        Self {
            scheduler: Scheduler::new(),
            on_sample,
        }
    }

    /// Returns an immutable reference to the animation scheduler.
    #[must_use]
    pub const fn scheduler(&self) -> &Scheduler<T> {
        &self.scheduler
    }

    /// Returns a mutable reference to the animation scheduler.
    pub fn scheduler_mut(&mut self) -> &mut Scheduler<T> {
        &mut self.scheduler
    }
}

impl<T, F> FrameCallback for ScheduledRuntime<T, F>
where
    T: AnimationDriver,
    F: FnMut(&AnimationHandle, T::Frame),
{
    fn on_frame(&mut self, step: FrameStep) -> bool {
        let timestamp_ms = step.timestamp.as_nanos() as f64 / 1_000_000.0;
        self.scheduler.tick(timestamp_ms, |handle, frame| {
            (self.on_sample)(handle, frame)
        });
        self.scheduler.needs_frames()
    }
}

/// Coordinates host frame callbacks with runtime lifecycle transitions.
///
/// The host remains responsible for the native event loop and frame clock.
/// Suspending clears the previous timestamp so background time is not included
/// in the first delta after resume.
#[derive(Debug, Clone)]
pub struct NativeRuntime<C> {
    callback: C,
    state: RuntimeState,
    last_timestamp: Option<FrameTimestamp>,
    frame_requested: bool,
}

impl<C> NativeRuntime<C>
where
    C: FrameCallback,
{
    /// Creates an idle runtime around a frame callback.
    #[must_use]
    pub const fn new(callback: C) -> Self {
        Self {
            callback,
            state: RuntimeState::Idle,
            last_timestamp: None,
            frame_requested: false,
        }
    }

    /// Returns the current runtime state.
    #[must_use]
    pub const fn state(&self) -> RuntimeState {
        self.state
    }

    /// Returns whether the host should schedule another frame.
    #[must_use]
    pub const fn frame_requested(&self) -> bool {
        self.frame_requested
    }

    /// Returns an immutable reference to the callback.
    #[must_use]
    pub const fn callback(&self) -> &C {
        &self.callback
    }

    /// Returns a mutable reference to the callback.
    pub fn callback_mut(&mut self) -> &mut C {
        &mut self.callback
    }

    /// Starts an idle runtime and requests its first frame.
    pub fn start(&mut self) {
        if self.state == RuntimeState::Idle {
            self.state = RuntimeState::Running;
            self.last_timestamp = None;
            self.frame_requested = true;
        }
    }

    /// Suspends a running runtime and stops requesting frames.
    pub fn suspend(&mut self) {
        if self.state == RuntimeState::Running {
            self.state = RuntimeState::Suspended;
            self.last_timestamp = None;
            self.frame_requested = false;
        }
    }

    /// Resumes a suspended runtime and requests a fresh frame.
    pub fn resume(&mut self) {
        if self.state == RuntimeState::Suspended {
            self.state = RuntimeState::Running;
            self.last_timestamp = None;
            self.frame_requested = true;
        }
    }

    /// Requests a frame after new work is added while the runtime is running.
    pub fn request_frame(&mut self) {
        if self.state == RuntimeState::Running {
            self.frame_requested = true;
        }
    }

    /// Permanently stops the runtime. A stopped runtime cannot be restarted.
    pub fn stop(&mut self) {
        self.state = RuntimeState::Stopped;
        self.last_timestamp = None;
        self.frame_requested = false;
    }

    /// Delivers a host timestamp to the callback when the runtime is running.
    ///
    /// Returns an error for backwards timestamps without invoking the callback.
    /// Returns false when the runtime is not accepting frames.
    pub fn on_frame(&mut self, timestamp: FrameTimestamp) -> Result<bool, RuntimeError> {
        if self.state != RuntimeState::Running || !self.frame_requested {
            return Ok(false);
        }

        let delta_nanos = match self.last_timestamp {
            Some(previous) => timestamp
                .elapsed_since(previous)
                .ok_or(RuntimeError::NonMonotonicTimestamp)?,
            None => 0,
        };

        let step = FrameStep {
            timestamp,
            delta_nanos,
        };
        self.last_timestamp = Some(timestamp);
        self.frame_requested = self.callback.on_frame(step);
        Ok(self.frame_requested)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FrameCallback, FrameStep, NativeRuntime, RuntimeError, RuntimeState, ScheduledRuntime,
    };
    use katang_core::{Animation, AnimationConfig, AnimationFrame};
    use katang_render::FrameTimestamp;

    #[derive(Debug, Default)]
    struct Recorder {
        steps: Vec<FrameStep>,
        keep_running: bool,
    }

    impl FrameCallback for Recorder {
        fn on_frame(&mut self, step: FrameStep) -> bool {
            self.steps.push(step);
            self.keep_running
        }
    }

    #[test]
    fn scheduled_runtime_advances_animations_and_stops_when_complete() {
        let samples = std::cell::RefCell::new(Vec::new());
        let mut runtime = NativeRuntime::new(ScheduledRuntime::new(|_, frame: AnimationFrame| {
            samples.borrow_mut().push(frame.progress);
        }));
        let handle = runtime
            .callback_mut()
            .scheduler_mut()
            .add(Animation::new(AnimationConfig::new(100.0)))
            .expect("animation handle");
        runtime
            .callback_mut()
            .scheduler_mut()
            .play(&handle, 0.0)
            .expect("animation starts");

        runtime.start();
        assert!(
            runtime
                .on_frame(FrameTimestamp::from_nanos(50_000_000))
                .expect("first frame")
        );
        assert!(
            !runtime
                .on_frame(FrameTimestamp::from_nanos(100_000_000))
                .expect("completion frame")
        );
        assert_eq!(*samples.borrow(), [0.5, 1.0]);
        assert!(!runtime.frame_requested());
    }

    #[test]
    fn scheduled_runtime_keeps_delayed_animations_alive() {
        let samples = std::cell::RefCell::new(Vec::new());
        let mut runtime = NativeRuntime::new(ScheduledRuntime::new(|_, frame: AnimationFrame| {
            samples.borrow_mut().push(frame.progress);
        }));
        let handle = runtime
            .callback_mut()
            .scheduler_mut()
            .add(Animation::new(AnimationConfig::new(100.0).with_delay(25.0)))
            .expect("animation handle");
        runtime
            .callback_mut()
            .scheduler_mut()
            .play(&handle, 0.0)
            .expect("animation starts");

        runtime.start();
        assert!(
            runtime
                .on_frame(FrameTimestamp::from_nanos(10_000_000))
                .expect("delayed frame")
        );
        assert!(samples.borrow().is_empty());
        assert!(
            runtime
                .on_frame(FrameTimestamp::from_nanos(75_000_000))
                .expect("active frame")
        );
        assert_eq!(*samples.borrow(), [0.5]);
    }

    #[test]
    fn starts_and_requests_first_frame() {
        let mut runtime = NativeRuntime::new(Recorder::default());
        assert_eq!(runtime.state(), RuntimeState::Idle);
        runtime.start();
        assert_eq!(runtime.state(), RuntimeState::Running);
        assert!(runtime.frame_requested());
    }

    #[test]
    fn computes_monotonic_deltas() {
        let callback = Recorder {
            keep_running: true,
            ..Recorder::default()
        };
        let mut runtime = NativeRuntime::new(callback);
        runtime.start();
        assert!(runtime.on_frame(FrameTimestamp::from_nanos(100)).unwrap());
        assert!(runtime.on_frame(FrameTimestamp::from_nanos(140)).unwrap());
        assert_eq!(runtime.callback().steps[0].delta_nanos, 0);
        assert_eq!(runtime.callback().steps[1].delta_nanos, 40);
    }

    #[test]
    fn rejects_backwards_timestamps_without_calling_callback() {
        let callback = Recorder {
            keep_running: true,
            ..Recorder::default()
        };
        let mut runtime = NativeRuntime::new(callback);
        runtime.start();
        runtime.on_frame(FrameTimestamp::from_nanos(20)).unwrap();
        assert_eq!(
            runtime.on_frame(FrameTimestamp::from_nanos(10)),
            Err(RuntimeError::NonMonotonicTimestamp)
        );
        assert_eq!(runtime.callback().steps.len(), 1);
        assert!(runtime.frame_requested());
    }

    #[test]
    fn request_frame_is_ignored_while_suspended_or_stopped() {
        let mut runtime = NativeRuntime::new(Recorder::default());
        runtime.start();
        runtime.suspend();
        runtime.request_frame();
        assert!(!runtime.frame_requested());

        runtime.resume();
        assert!(runtime.frame_requested());
        runtime.stop();
        runtime.request_frame();
        assert!(!runtime.frame_requested());
    }

    #[test]
    fn repeated_lifecycle_calls_preserve_frame_demand() {
        let mut runtime = NativeRuntime::new(Recorder::default());
        runtime.start();
        runtime.start();
        assert!(runtime.frame_requested());

        runtime.suspend();
        runtime.suspend();
        assert!(!runtime.frame_requested());

        runtime.resume();
        runtime.resume();
        assert!(runtime.frame_requested());

        runtime.stop();
        runtime.stop();
        assert!(!runtime.frame_requested());
    }

    #[test]
    fn suspend_and_resume_exclude_background_time() {
        let callback = Recorder {
            keep_running: true,
            ..Recorder::default()
        };
        let mut runtime = NativeRuntime::new(callback);
        runtime.start();
        runtime.on_frame(FrameTimestamp::from_nanos(100)).unwrap();
        runtime.suspend();
        assert!(!runtime.frame_requested());
        assert!(!runtime.on_frame(FrameTimestamp::from_nanos(1_000)).unwrap());
        runtime.resume();
        runtime.on_frame(FrameTimestamp::from_nanos(5_000)).unwrap();
        assert_eq!(runtime.callback().steps[1].delta_nanos, 0);
    }

    #[test]
    fn callback_can_stop_future_frame_requests() {
        let mut runtime = NativeRuntime::new(Recorder::default());
        runtime.start();
        assert!(!runtime.on_frame(FrameTimestamp::from_nanos(1)).unwrap());
        assert!(!runtime.frame_requested());
        assert!(!runtime.on_frame(FrameTimestamp::from_nanos(2)).unwrap());
    }

    #[test]
    fn new_work_can_request_a_frame_after_idle() {
        let mut runtime = NativeRuntime::new(Recorder::default());
        runtime.start();
        runtime.on_frame(FrameTimestamp::from_nanos(1)).unwrap();
        assert!(!runtime.frame_requested());
        runtime.request_frame();
        assert!(runtime.frame_requested());
    }

    #[test]
    fn stopped_runtime_cannot_restart() {
        let mut runtime = NativeRuntime::new(Recorder::default());
        runtime.start();
        runtime.stop();
        runtime.start();
        assert_eq!(runtime.state(), RuntimeState::Stopped);
        assert!(!runtime.frame_requested());
    }
}

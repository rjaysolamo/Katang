#![forbid(unsafe_code)]
//! Generic, renderer-independent scheduling for Katang animations.
//!
//! The scheduler does not create threads or own a frame clock. The host calls
//! [Scheduler::tick] from its platform frame callback and supplies one
//! monotonic timestamp for every animation in that frame.
//!
//! # Scheduling typed animations
//!
//! A [Scheduler] is homogeneous: each entry has the same animation type and
//! implements [katang_core::AnimationDriver]. Use separate schedulers when
//! animation types differ. Register animations with [Scheduler::add], retain
//! their [AnimationHandle] values, and use those handles for lifecycle
//! operations and to identify frames in the tick callback. Handles are scoped
//! to the scheduler that created them; a handle from another scheduler is
//! rejected even if its numeric identifier happens to match.
//!
//! # Host frame-loop contract
//!
//! The host owns the event loop and monotonic clock. Start or resume entries
//! with timestamps from that clock, then call [Scheduler::tick] once per host
//! frame using the same timestamp for every entry. The callback receives each
//! produced frame alongside a borrowed handle. It must not mutate the scheduler
//! while the scheduler is being ticked. A non-finite tick timestamp is ignored
//! and produces zero sampled frames.
//!
//! Use [Scheduler::needs_frames] to decide whether another frame is needed:
//! scheduled and running entries require frames; idle, paused, completed, and
//! cancelled entries do not. After consuming final frames, call
//! [Scheduler::remove_finished] outside the frame callback to remove completed
//! and cancelled entries. Use [Scheduler::remove] when a specific entry should
//! be removed immediately and its animation value returned.
//!
//! # Example: two tweens on one frame clock
//!
//! This example uses the tween and easing crates, which are development
//! dependencies of this crate and are available when running its doctests.
//!
//! ~~~
//! use katang_core::AnimationConfig;
//! use katang_easing::Ease;
//! use katang_scheduler::Scheduler;
//! use katang_tween::Tween;
//!
//! # fn main() -> Result<(), katang_scheduler::SchedulerError> {
//! let mut scheduler: Scheduler<Tween<f64>> = Scheduler::new();
//! let position = scheduler.add(
//!     Tween::new(0.0_f64, 320.0, AnimationConfig::new(500.0))
//!         .with_ease(Ease::OutCubic),
//! )?;
//! let opacity = scheduler.add(
//!     Tween::new(0.0_f64, 1.0, AnimationConfig::new(250.0))
//!         .with_ease(Ease::OutSine),
//! )?;
//!
//! scheduler.play(&position, 0.0)?;
//! scheduler.play(&opacity, 0.0)?;
//! let mut position_value = None;
//! scheduler.tick(125.0, |handle, frame| {
//!     if handle == &position {
//!         position_value = Some(frame.value);
//!     }
//! });
//! assert!(position_value.is_some());
//! assert!(scheduler.needs_frames());
//! scheduler.pause(&opacity, 125.0)?;
//! scheduler.cancel(&position)?;
//! assert_eq!(scheduler.remove_finished(), 1);
//! # Ok(())
//! # }
//! ~~~
//!
//! # Lifecycle and errors
//!
//! Per-entry operations such as [Scheduler::play], [Scheduler::pause],
//! [Scheduler::resume], [Scheduler::cancel], [Scheduler::reset], and
//! [Scheduler::state] return [SchedulerError::UnknownHandle] when given a
//! handle not registered with that scheduler. [Scheduler::add] returns
//! [SchedulerError::HandleExhausted] if no further unique handle can be
//! allocated. Bulk operations apply the corresponding transition to every
//! registered entry and do not require handles.

use std::sync::Arc;

use katang_core::{AnimationDriver, AnimationState};

/// Stable identifier for an animation registered with a scheduler.
#[derive(Debug, Clone)]
pub struct AnimationHandle {
    scheduler_id: Arc<()>,
    id: u64,
}

impl PartialEq for AnimationHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.scheduler_id, &other.scheduler_id) && self.id == other.id
    }
}

impl Eq for AnimationHandle {}

impl std::hash::Hash for AnimationHandle {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&(Arc::as_ptr(&self.scheduler_id) as usize), state);
        std::hash::Hash::hash(&self.id, state);
    }
}

/// Errors returned by scheduler operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulerError {
    /// The supplied handle is not registered with this scheduler.
    UnknownHandle,
    /// No additional unique animation handles can be allocated.
    HandleExhausted,
}

impl std::fmt::Display for SchedulerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownHandle => formatter.write_str("animation handle is not registered"),
            Self::HandleExhausted => formatter.write_str("animation handle space is exhausted"),
        }
    }
}

impl std::error::Error for SchedulerError {}

#[derive(Debug)]
struct Entry<T> {
    handle: AnimationHandle,
    animation: T,
}

/// Drives multiple animations of the same type with a shared frame timestamp.
///
/// A scheduler is generic over its animation type. This keeps each scheduler
/// homogeneous and avoids trait-object dispatch in the frame loop. A scheduler
/// can hold core animations or typed tweens; custom animation types can
/// participate by implementing AnimationDriver.
///
/// See the basic_scheduler example for a complete typed-tween integration.
#[derive(Debug)]
pub struct Scheduler<T: AnimationDriver> {
    entries: Vec<Entry<T>>,
    scheduler_id: Arc<()>,
    next_handle: Option<u64>,
}

impl<T: AnimationDriver> Default for Scheduler<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            scheduler_id: Arc::new(()),
            next_handle: Some(1),
        }
    }
}

impl<T: AnimationDriver> Scheduler<T> {
    /// Creates an empty scheduler.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an animation and returns its stable handle.
    ///
    /// Handles are scoped to the scheduler that created them and are never
    /// reused during that scheduler's lifetime. A handle from another
    /// scheduler is rejected even when both schedulers have an entry with
    /// the same local numeric ID.
    pub fn add(&mut self, animation: T) -> Result<AnimationHandle, SchedulerError> {
        let id = self.next_handle.ok_or(SchedulerError::HandleExhausted)?;
        self.next_handle = id.checked_add(1);
        let handle = AnimationHandle {
            scheduler_id: Arc::clone(&self.scheduler_id),
            id,
        };
        self.entries.push(Entry {
            handle: handle.clone(),
            animation,
        });
        Ok(handle)
    }

    /// Starts the animation associated with handle.
    pub fn play(&mut self, handle: &AnimationHandle, now_ms: f64) -> Result<(), SchedulerError> {
        self.get_mut(handle)?.play(now_ms);
        Ok(())
    }

    /// Pauses the animation associated with handle.
    pub fn pause(&mut self, handle: &AnimationHandle, now_ms: f64) -> Result<(), SchedulerError> {
        self.get_mut(handle)?.pause(now_ms);
        Ok(())
    }

    /// Resumes the animation associated with handle.
    pub fn resume(&mut self, handle: &AnimationHandle, now_ms: f64) -> Result<(), SchedulerError> {
        self.get_mut(handle)?.resume(now_ms);
        Ok(())
    }

    /// Cancels the animation associated with handle.
    pub fn cancel(&mut self, handle: &AnimationHandle) -> Result<(), SchedulerError> {
        self.get_mut(handle)?.cancel();
        Ok(())
    }

    /// Resets the animation associated with handle.
    pub fn reset(&mut self, handle: &AnimationHandle) -> Result<(), SchedulerError> {
        self.get_mut(handle)?.reset();
        Ok(())
    }

    /// Starts every registered animation at the same monotonic timestamp.
    pub fn play_all(&mut self, now_ms: f64) {
        for entry in &mut self.entries {
            entry.animation.play(now_ms);
        }
    }

    /// Pauses every registered animation at the same monotonic timestamp.
    pub fn pause_all(&mut self, now_ms: f64) {
        for entry in &mut self.entries {
            entry.animation.pause(now_ms);
        }
    }

    /// Resumes every paused animation at the same monotonic timestamp.
    pub fn resume_all(&mut self, now_ms: f64) {
        for entry in &mut self.entries {
            entry.animation.resume(now_ms);
        }
    }

    /// Cancels every registered animation.
    pub fn cancel_all(&mut self) {
        for entry in &mut self.entries {
            entry.animation.cancel();
        }
    }

    /// Resets every registered animation to its initial state.
    pub fn reset_all(&mut self) {
        for entry in &mut self.entries {
            entry.animation.reset();
        }
    }

    /// Returns the lifecycle state for a registered animation.
    pub fn state(&self, handle: &AnimationHandle) -> Result<AnimationState, SchedulerError> {
        self.entries
            .iter()
            .find(|entry| &entry.handle == handle)
            .map(|entry| entry.animation.state())
            .ok_or(SchedulerError::UnknownHandle)
    }

    /// Removes an animation and returns ownership of it.
    pub fn remove(&mut self, handle: &AnimationHandle) -> Result<T, SchedulerError> {
        let index = self
            .entries
            .iter()
            .position(|entry| &entry.handle == handle)
            .ok_or(SchedulerError::UnknownHandle)?;
        Ok(self.entries.remove(index).animation)
    }

    /// Removes all completed and cancelled animations.
    ///
    /// Returns the number of removed entries. Call this outside the frame
    /// callback when the host no longer needs to inspect their final states.
    pub fn remove_finished(&mut self) -> usize {
        let previous_len = self.entries.len();
        self.entries.retain(|entry| {
            !matches!(
                entry.animation.state(),
                AnimationState::Completed | AnimationState::Cancelled
            )
        });
        previous_len - self.entries.len()
    }

    /// Advances all registered animations with one monotonic timestamp.
    ///
    /// The callback receives a borrowed handle and its produced frame. No
    /// frame collection or per-frame handle clone is allocated by the scheduler.
    /// A non-finite timestamp is ignored and returns zero.
    ///
    /// The callback must not attempt to mutate this scheduler while it is
    /// being ticked.
    pub fn tick(
        &mut self,
        now_ms: f64,
        mut on_frame: impl FnMut(&AnimationHandle, T::Frame),
    ) -> usize {
        if !now_ms.is_finite() {
            return 0;
        }
        let mut sampled = 0;
        for entry in &mut self.entries {
            if let Some(frame) = entry.animation.tick(now_ms) {
                sampled += 1;
                on_frame(&entry.handle, frame);
            }
        }
        sampled
    }

    /// Returns whether any animation still requires frame progression.
    ///
    /// Scheduled and running animations require frames. Idle, paused,
    /// completed, and cancelled animations do not.
    #[must_use]
    pub fn needs_frames(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.animation.state(),
                AnimationState::Scheduled | AnimationState::Running
            )
        })
    }

    /// Returns the number of registered animations.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether no animations are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn get_mut(&mut self, handle: &AnimationHandle) -> Result<&mut T, SchedulerError> {
        self.entries
            .iter_mut()
            .find(|entry| &entry.handle == handle)
            .map(|entry| &mut entry.animation)
            .ok_or(SchedulerError::UnknownHandle)
    }
}

#[cfg(test)]
mod tests {
    use super::{Scheduler, SchedulerError};
    use katang_core::{Animation, AnimationConfig, AnimationState};

    fn animation(duration_ms: f64) -> Animation {
        Animation::new(AnimationConfig::new(duration_ms))
    }

    #[test]
    fn ticks_multiple_animations_with_one_timestamp() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let first = scheduler.add(animation(100.0)).expect("first handle");
        let second = scheduler.add(animation(200.0)).expect("second handle");
        scheduler.play(&first, 0.0).expect("first starts");
        scheduler.play(&second, 0.0).expect("second starts");
        let mut samples = Vec::new();
        let count = scheduler.tick(50.0, |handle, frame| {
            samples.push((handle.clone(), frame.progress));
        });
        assert_eq!(count, 2);
        assert_eq!(samples, [(first.clone(), 0.5), (second.clone(), 0.25)]);
    }

    #[test]
    fn pause_resume_and_cancel_target_only_the_requested_handle() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let first = scheduler.add(animation(100.0)).expect("first handle");
        let second = scheduler.add(animation(100.0)).expect("second handle");
        scheduler.play(&first, 0.0).expect("first starts");
        scheduler.play(&second, 0.0).expect("second starts");
        scheduler.pause(&first, 25.0).expect("first pauses");
        scheduler.cancel(&second).expect("second cancels");
        assert_eq!(scheduler.state(&first), Ok(AnimationState::Paused));
        assert_eq!(scheduler.state(&second), Ok(AnimationState::Cancelled));
        scheduler.resume(&first, 75.0).expect("first resumes");
        let mut progress = None;
        scheduler.tick(100.0, |_, frame| progress = Some(frame.progress));
        assert_eq!(progress, Some(0.5));
    }

    #[test]
    fn removes_completed_and_cancelled_animations_without_reusing_handles() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let completed = scheduler.add(animation(0.0)).expect("completed handle");
        let cancelled = scheduler.add(animation(100.0)).expect("cancelled handle");
        scheduler.play(&completed, 0.0).expect("starts");
        scheduler.tick(0.0, |_, _| {});
        scheduler.cancel(&cancelled).expect("cancels");

        assert_eq!(scheduler.remove_finished(), 2);
        assert_eq!(
            scheduler.state(&completed),
            Err(SchedulerError::UnknownHandle)
        );
        assert_eq!(
            scheduler.state(&cancelled),
            Err(SchedulerError::UnknownHandle)
        );

        let next = scheduler.add(animation(10.0)).expect("next handle");
        assert_ne!(completed, next);
        assert_ne!(cancelled, next);
    }

    #[test]
    fn remove_returns_only_the_requested_animation() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let first = scheduler.add(animation(100.0)).expect("first handle");
        let second = scheduler.add(animation(200.0)).expect("second handle");

        let removed = scheduler.remove(&first).expect("removes first");
        assert_eq!(removed.state(), AnimationState::Idle);
        assert_eq!(scheduler.state(&first), Err(SchedulerError::UnknownHandle));
        assert_eq!(scheduler.state(&second), Ok(AnimationState::Idle));
        assert_eq!(scheduler.len(), 1);
    }

    #[test]
    fn bulk_lifecycle_operations_preserve_handles() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let first = scheduler.add(animation(100.0)).expect("first handle");
        let second = scheduler.add(animation(200.0)).expect("second handle");

        scheduler.play_all(0.0);
        assert_eq!(scheduler.state(&first), Ok(AnimationState::Running));
        assert_eq!(scheduler.state(&second), Ok(AnimationState::Running));

        scheduler.pause_all(25.0);
        assert_eq!(scheduler.state(&first), Ok(AnimationState::Paused));
        assert_eq!(scheduler.state(&second), Ok(AnimationState::Paused));

        scheduler.resume_all(75.0);
        assert_eq!(scheduler.state(&first), Ok(AnimationState::Running));
        assert_eq!(scheduler.state(&second), Ok(AnimationState::Running));

        scheduler.cancel_all();
        assert_eq!(scheduler.state(&first), Ok(AnimationState::Cancelled));
        assert_eq!(scheduler.state(&second), Ok(AnimationState::Cancelled));

        scheduler.reset_all();
        assert_eq!(scheduler.state(&first), Ok(AnimationState::Idle));
        assert_eq!(scheduler.state(&second), Ok(AnimationState::Idle));
        assert_eq!(scheduler.len(), 2);
    }

    #[test]
    fn rejects_handles_from_another_scheduler() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let mut other: Scheduler<Animation> = Scheduler::new();
        let foreign_handle = other.add(animation(100.0)).expect("foreign handle");
        assert_eq!(
            scheduler.cancel(&foreign_handle),
            Err(SchedulerError::UnknownHandle)
        );
    }

    #[test]
    fn completed_and_cancelled_animations_can_be_reset_and_replayed() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let completed = scheduler.add(animation(100.0)).expect("completed handle");
        let cancelled = scheduler.add(animation(100.0)).expect("cancelled handle");

        scheduler.play(&completed, 0.0).expect("starts");
        assert_eq!(scheduler.tick(100.0, |_, _| {}), 1);
        assert_eq!(scheduler.state(&completed), Ok(AnimationState::Completed));
        assert_eq!(scheduler.tick(101.0, |_, _| {}), 0);

        scheduler
            .reset(&completed)
            .expect("resets completed animation");
        scheduler
            .play(&completed, 200.0)
            .expect("replays completed animation");
        let mut completed_progress = None;
        scheduler.tick(250.0, |_, frame| completed_progress = Some(frame.progress));
        assert_eq!(completed_progress, Some(0.5));

        scheduler.cancel(&cancelled).expect("cancels");
        scheduler
            .reset(&cancelled)
            .expect("resets cancelled animation");
        scheduler
            .play(&cancelled, 0.0)
            .expect("replays cancelled animation");
        let mut cancelled_progress = None;
        scheduler.tick(50.0, |handle, frame| {
            if handle == &cancelled {
                cancelled_progress = Some(frame.progress);
            }
        });
        assert_eq!(cancelled_progress, Some(0.5));
    }

    #[test]
    fn removing_one_animation_does_not_interrupt_the_others() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let removed = scheduler.add(animation(100.0)).expect("removed handle");
        let retained = scheduler.add(animation(200.0)).expect("retained handle");
        scheduler.play_all(0.0);

        let removed_animation = scheduler.remove(&removed).expect("removes animation");
        assert_eq!(removed_animation.state(), AnimationState::Running);
        assert_eq!(scheduler.len(), 1);

        let mut samples = Vec::new();
        let count = scheduler.tick(50.0, |handle, frame| {
            samples.push((handle.clone(), frame.progress));
        });
        assert_eq!(count, 1);
        assert_eq!(samples, [(retained, 0.25)]);
    }

    #[test]
    fn rejects_foreign_handles_for_every_handle_operation() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let mut other: Scheduler<Animation> = Scheduler::new();
        let foreign = other.add(animation(100.0)).expect("foreign handle");

        assert_eq!(
            scheduler.play(&foreign, 0.0),
            Err(SchedulerError::UnknownHandle)
        );
        assert_eq!(
            scheduler.pause(&foreign, 0.0),
            Err(SchedulerError::UnknownHandle)
        );
        assert_eq!(
            scheduler.resume(&foreign, 0.0),
            Err(SchedulerError::UnknownHandle)
        );
        assert_eq!(
            scheduler.cancel(&foreign),
            Err(SchedulerError::UnknownHandle)
        );
        assert_eq!(
            scheduler.reset(&foreign),
            Err(SchedulerError::UnknownHandle)
        );
        assert_eq!(
            scheduler.state(&foreign),
            Err(SchedulerError::UnknownHandle)
        );
        assert!(matches!(
            scheduler.remove(&foreign),
            Err(SchedulerError::UnknownHandle)
        ));
    }

    #[test]
    fn schedules_delayed_animations_without_emitting_early_frames() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let delayed = scheduler
            .add(Animation::new(AnimationConfig::new(100.0).with_delay(50.0)))
            .expect("delayed handle");

        scheduler.play(&delayed, 0.0).expect("starts");
        assert_eq!(scheduler.state(&delayed), Ok(AnimationState::Scheduled));
        assert_eq!(scheduler.tick(25.0, |_, _| {}), 0);
        assert_eq!(scheduler.state(&delayed), Ok(AnimationState::Scheduled));

        let mut progress = None;
        assert_eq!(
            scheduler.tick(100.0, |handle, frame| {
                if handle == &delayed {
                    progress = Some(frame.progress);
                }
            }),
            1
        );
        assert_eq!(progress, Some(0.5));
        assert_eq!(scheduler.state(&delayed), Ok(AnimationState::Running));
    }

    #[test]
    fn pausing_a_scheduled_animation_preserves_its_remaining_delay() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let delayed = scheduler
            .add(Animation::new(AnimationConfig::new(100.0).with_delay(50.0)))
            .expect("delayed handle");

        scheduler.play(&delayed, 0.0).expect("starts");
        scheduler
            .pause(&delayed, 25.0)
            .expect("pauses before delay");
        assert_eq!(scheduler.state(&delayed), Ok(AnimationState::Paused));
        scheduler.resume(&delayed, 75.0).expect("resumes");

        assert_eq!(scheduler.tick(99.0, |_, _| {}), 0);
        assert_eq!(scheduler.state(&delayed), Ok(AnimationState::Scheduled));

        let mut progress = None;
        assert_eq!(
            scheduler.tick(100.0, |_, frame| progress = Some(frame.progress)),
            1
        );
        assert_eq!(progress, Some(0.0));
    }

    #[test]
    fn reports_frame_demand_for_scheduled_and_running_animations() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let delayed = scheduler
            .add(Animation::new(AnimationConfig::new(100.0).with_delay(50.0)))
            .expect("delayed handle");
        assert!(!scheduler.needs_frames());
        scheduler.play(&delayed, 0.0).expect("starts");
        assert!(scheduler.needs_frames());
        scheduler.pause(&delayed, 10.0).expect("pauses");
        assert!(!scheduler.needs_frames());
        scheduler.resume(&delayed, 20.0).expect("resumes");
        assert!(scheduler.needs_frames());
        scheduler.cancel(&delayed).expect("cancels");
        assert!(!scheduler.needs_frames());
    }

    #[test]
    fn ignores_non_finite_timestamps() {
        let mut scheduler: Scheduler<Animation> = Scheduler::new();
        let handle = scheduler.add(animation(100.0)).expect("handle");
        scheduler.play(&handle, 0.0).expect("starts");
        assert_eq!(scheduler.tick(f64::NAN, |_, _| {}), 0);
        assert_eq!(scheduler.state(&handle), Ok(AnimationState::Running));
    }
}

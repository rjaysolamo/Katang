#![forbid(unsafe_code)]
//! Browser-independent timeline primitives.
//!
//! A timeline starts each contained [`katang_core::Animation`] at the supplied
//! host timestamp plus its entry offset. The host continues to advance all
//! entries with timestamps from that same monotonic millisecond clock.
//!
//! ```
//! use katang_core::{Animation, AnimationConfig};
//! use katang_timeline::Timeline;
//!
//! let mut timeline = Timeline::new();
//! timeline.add(0.0, Animation::new(AnimationConfig::new(100.0)));
//! timeline.add(50.0, Animation::new(AnimationConfig::new(100.0)));
//! timeline.play(1_000.0);
//! let frames = timeline.tick(1_050.0);
//! assert_eq!(frames.len(), 2);
//! assert_eq!(frames[0].1.progress, 0.5);
//! assert_eq!(frames[1].1.progress, 0.0);
//! ```
//!
//! Offsets adjust child start timestamps; they do not add labels, sequencing
//! rules, repeat behavior, or conflict resolution. Those capabilities are not
//! part of this timeline API.

use katang_core::{Animation, AnimationFrame};

/// A timeline entry with an absolute offset from timeline start.
#[derive(Debug, Clone, Copy)]
pub struct TimelineEntry {
    /// Offset in milliseconds.
    pub offset_ms: f64,
    /// Animation controlled by this entry.
    pub animation: Animation,
}

/// A simple deterministic timeline.
///
/// Entries are advanced using the same timestamp. More advanced sequencing,
/// labels, repeats, and conflict resolution are planned for later releases.
#[derive(Debug, Default)]
pub struct Timeline {
    entries: Vec<TimelineEntry>,
    started_at_ms: Option<f64>,
}

impl Timeline {
    /// Creates an empty timeline.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an animation at an offset from timeline start.
    pub fn add(&mut self, offset_ms: f64, animation: Animation) {
        if offset_ms.is_finite() {
            self.entries.push(TimelineEntry {
                offset_ms: offset_ms.max(0.0),
                animation,
            });
        }
    }

    /// Starts all entries relative to the supplied monotonic timestamp.
    pub fn play(&mut self, now_ms: f64) {
        if !now_ms.is_finite() {
            return;
        }
        self.started_at_ms = Some(now_ms);
        for entry in &mut self.entries {
            let entry_start_ms = now_ms + entry.offset_ms;
            if entry_start_ms.is_finite() {
                entry.animation.play(entry_start_ms);
            } else {
                entry.animation.reset();
            }
        }
    }

    /// Advances every entry and returns the frames produced on this tick.
    pub fn tick(&mut self, now_ms: f64) -> Vec<(usize, AnimationFrame)> {
        let mut frames = Vec::with_capacity(self.entries.len());
        if !now_ms.is_finite() {
            return frames;
        }
        for (index, entry) in self.entries.iter_mut().enumerate() {
            if let Some(frame) = entry.animation.tick(now_ms) {
                frames.push((index, frame));
            }
        }
        frames
    }

    /// Returns the number of timeline entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the timeline has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::Timeline;
    use katang_core::{Animation, AnimationConfig};

    #[test]
    fn starts_entries_at_offsets() {
        let mut timeline = Timeline::new();
        timeline.add(0.0, Animation::new(AnimationConfig::new(100.0)));
        timeline.add(50.0, Animation::new(AnimationConfig::new(100.0)));
        timeline.play(0.0);

        let first = timeline.tick(50.0);
        assert_eq!(first.len(), 2);
        assert!((first[0].1.progress - 0.5).abs() < f64::EPSILON);
        assert_eq!(first[1].1.progress, 0.0);
    }

    #[test]
    fn overflowing_entry_start_is_skipped_without_blocking_valid_entries() {
        let mut timeline = Timeline::new();
        timeline.add(
            f64::MAX,
            Animation::new(AnimationConfig::new(100.0)),
        );
        timeline.add(0.0, Animation::new(AnimationConfig::new(100.0)));

        timeline.play(f64::MAX);

        let frames = timeline.tick(f64::MAX);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].0, 1);
        assert_eq!(frames[0].1.progress, 0.0);
    }
}

#![forbid(unsafe_code)]
//! Renderer-independent text grouping and deterministic stagger timing.
//!
//! Font shaping, glyph rasterization, and text layout remain owned by an
//! external text stack. This crate consumes its glyph ranges and calculates
//! per-glyph animation start offsets without owning an animation clock.

/// A half-open range of glyph indices supplied by an external text layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphRange {
    start: usize,
    end: usize,
}

impl GlyphRange {
    /// Creates a non-empty half-open glyph range.
    pub fn new(start: usize, end: usize) -> Result<Self, TextAnimationError> {
        if start >= end {
            return Err(TextAnimationError::InvalidGlyphRange);
        }
        Ok(Self { start, end })
    }

    /// Returns the first glyph index in the range.
    #[must_use]
    pub const fn start(self) -> usize {
        self.start
    }

    /// Returns the exclusive end glyph index.
    #[must_use]
    pub const fn end(self) -> usize {
        self.end
    }
}

/// The unit used to distribute stagger delays across a text run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextGrouping {
    /// Stagger every shaped glyph independently.
    Glyph,
    /// Stagger externally supplied character-cluster ranges.
    Character,
    /// Stagger externally supplied word ranges.
    Word,
    /// Stagger externally supplied line ranges.
    Line,
}

/// Direction in which stagger delays are assigned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StaggerDirection {
    /// The first group starts immediately.
    #[default]
    Forward,
    /// The last group starts immediately.
    Reverse,
}

/// Errors returned while validating text layout and stagger configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAnimationError {
    /// A glyph range must be non-empty.
    InvalidGlyphRange,
    /// Group ranges must partition the complete glyph run in order.
    InvalidGrouping,
    /// Stagger intervals must be finite and non-negative.
    InvalidInterval,
    /// The supplied animation start time must be finite.
    InvalidStartTime,
    /// Calculated stagger timing exceeded the finite f64 range.
    TimeOverflow,
}

impl std::fmt::Display for TextAnimationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidGlyphRange => formatter.write_str("glyph range must be non-empty"),
            Self::InvalidGrouping => {
                formatter.write_str("text groups must partition the glyph run in order")
            }
            Self::InvalidInterval => {
                formatter.write_str("stagger interval must be finite and non-negative")
            }
            Self::InvalidStartTime => formatter.write_str("animation start time must be finite"),
            Self::TimeOverflow => formatter.write_str("stagger start time overflowed"),
        }
    }
}

impl std::error::Error for TextAnimationError {}

/// Externally shaped glyph ranges grouped by character cluster, word, and line.
///
/// Each grouping must be an ordered, gap-free, non-overlapping partition of
/// 0..glyph_count. Character clusters may contain multiple glyphs, for example
/// when shaping produces a ligature or combining sequence. Whitespace and
/// other layout glyphs must also be represented in the supplied groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLayout {
    glyph_count: usize,
    characters: Vec<GlyphRange>,
    words: Vec<GlyphRange>,
    lines: Vec<GlyphRange>,
}

impl TextLayout {
    /// Creates a layout from externally measured and shaped glyph ranges.
    ///
    /// Empty text is represented by a zero glyph count and three empty group
    /// lists. Non-empty text requires every grouping to cover the full run.
    pub fn new(
        glyph_count: usize,
        characters: Vec<GlyphRange>,
        words: Vec<GlyphRange>,
        lines: Vec<GlyphRange>,
    ) -> Result<Self, TextAnimationError> {
        validate_partition(glyph_count, &characters)?;
        validate_partition(glyph_count, &words)?;
        validate_partition(glyph_count, &lines)?;

        Ok(Self {
            glyph_count,
            characters,
            words,
            lines,
        })
    }

    /// Returns the number of shaped glyphs in the run.
    #[must_use]
    pub const fn glyph_count(&self) -> usize {
        self.glyph_count
    }

    /// Returns the ranges used for the selected grouping.
    #[must_use]
    pub fn groups(&self, grouping: TextGrouping) -> &[GlyphRange] {
        match grouping {
            TextGrouping::Glyph => &[],
            TextGrouping::Character => &self.characters,
            TextGrouping::Word => &self.words,
            TextGrouping::Line => &self.lines,
        }
    }

    fn group_index(&self, grouping: TextGrouping, glyph_index: usize) -> Option<usize> {
        if glyph_index >= self.glyph_count {
            return None;
        }
        if grouping == TextGrouping::Glyph {
            return Some(glyph_index);
        }

        let ranges = self.groups(grouping);
        let index = ranges.partition_point(|range| range.end <= glyph_index);
        ranges
            .get(index)
            .filter(|range| range.start <= glyph_index && glyph_index < range.end)
            .map(|_| index)
    }

    fn group_count(&self, grouping: TextGrouping) -> usize {
        match grouping {
            TextGrouping::Glyph => self.glyph_count,
            _ => self.groups(grouping).len(),
        }
    }
}

fn validate_partition(
    glyph_count: usize,
    ranges: &[GlyphRange],
) -> Result<(), TextAnimationError> {
    if glyph_count == 0 {
        return if ranges.is_empty() {
            Ok(())
        } else {
            Err(TextAnimationError::InvalidGrouping)
        };
    }

    let mut next = 0;
    for range in ranges {
        if range.start != next || range.end > glyph_count {
            return Err(TextAnimationError::InvalidGrouping);
        }
        next = range.end;
    }

    if next == glyph_count {
        Ok(())
    } else {
        Err(TextAnimationError::InvalidGrouping)
    }
}

/// A deterministic per-group start-delay policy.
///
/// The interval is measured in milliseconds. The host applies each returned
/// start time to its existing tween, spring, or keyframe animation; this type
/// does not sample animation values or create a clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextAnimationPlan {
    grouping: TextGrouping,
    interval_ms: f64,
    direction: StaggerDirection,
}

impl TextAnimationPlan {
    /// Creates a stagger plan with a finite, non-negative interval.
    pub fn new(
        grouping: TextGrouping,
        interval_ms: f64,
        direction: StaggerDirection,
    ) -> Result<Self, TextAnimationError> {
        if !interval_ms.is_finite() || interval_ms < 0.0 {
            return Err(TextAnimationError::InvalidInterval);
        }

        Ok(Self {
            grouping,
            interval_ms,
            direction,
        })
    }

    /// Returns the selected grouping.
    #[must_use]
    pub const fn grouping(self) -> TextGrouping {
        self.grouping
    }

    /// Returns the configured delay between adjacent groups in milliseconds.
    #[must_use]
    pub const fn interval_ms(self) -> f64 {
        self.interval_ms
    }

    /// Returns the start delay for one glyph, or None when it is out of range.
    pub fn delay_for_glyph(
        self,
        layout: &TextLayout,
        glyph_index: usize,
    ) -> Result<Option<f64>, TextAnimationError> {
        let Some(group_index) = layout.group_index(self.grouping, glyph_index) else {
            return Ok(None);
        };
        let ordered_index = match self.direction {
            StaggerDirection::Forward => group_index,
            StaggerDirection::Reverse => layout.group_count(self.grouping) - 1 - group_index,
        };
        let delay = ordered_index as f64 * self.interval_ms;
        if delay.is_finite() {
            Ok(Some(delay))
        } else {
            Err(TextAnimationError::TimeOverflow)
        }
    }

    /// Returns the absolute start time for one glyph.
    ///
    /// The base time must be finite. An out-of-range glyph returns Ok(None).
    pub fn start_time_for_glyph(
        self,
        layout: &TextLayout,
        glyph_index: usize,
        base_time_ms: f64,
    ) -> Result<Option<f64>, TextAnimationError> {
        if !base_time_ms.is_finite() {
            return Err(TextAnimationError::InvalidStartTime);
        }
        let Some(delay) = self.delay_for_glyph(layout, glyph_index)? else {
            return Ok(None);
        };
        let start_time = base_time_ms + delay;
        if start_time.is_finite() {
            Ok(Some(start_time))
        } else {
            Err(TextAnimationError::TimeOverflow)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GlyphRange, StaggerDirection, TextAnimationError, TextAnimationPlan, TextGrouping,
        TextLayout,
    };

    fn range(start: usize, end: usize) -> GlyphRange {
        GlyphRange::new(start, end).expect("valid test range")
    }

    fn layout() -> TextLayout {
        TextLayout::new(
            6,
            vec![range(0, 1), range(1, 3), range(3, 4), range(4, 6)],
            vec![range(0, 3), range(3, 6)],
            vec![range(0, 6)],
        )
        .expect("valid test layout")
    }

    #[test]
    fn character_clusters_can_cover_multiple_glyphs() {
        let plan = TextAnimationPlan::new(
            TextGrouping::Character,
            20.0,
            StaggerDirection::Forward,
        )
        .expect("valid plan");
        let layout = layout();

        assert_eq!(plan.delay_for_glyph(&layout, 0), Ok(Some(0.0)));
        assert_eq!(plan.delay_for_glyph(&layout, 1), Ok(Some(20.0)));
        assert_eq!(plan.delay_for_glyph(&layout, 2), Ok(Some(20.0)));
        assert_eq!(plan.delay_for_glyph(&layout, 5), Ok(Some(60.0)));
    }

    #[test]
    fn word_grouping_assigns_one_delay_to_every_glyph_in_a_word() {
        let plan =
            TextAnimationPlan::new(TextGrouping::Word, 75.0, StaggerDirection::Forward)
                .expect("valid plan");
        let layout = layout();

        assert_eq!(plan.delay_for_glyph(&layout, 0), Ok(Some(0.0)));
        assert_eq!(plan.delay_for_glyph(&layout, 2), Ok(Some(0.0)));
        assert_eq!(plan.delay_for_glyph(&layout, 3), Ok(Some(75.0)));
        assert_eq!(plan.delay_for_glyph(&layout, 5), Ok(Some(75.0)));
    }

    #[test]
    fn reverse_stagger_starts_the_last_group_first() {
        let plan =
            TextAnimationPlan::new(TextGrouping::Word, 50.0, StaggerDirection::Reverse)
                .expect("valid plan");
        let layout = layout();

        assert_eq!(plan.delay_for_glyph(&layout, 0), Ok(Some(50.0)));
        assert_eq!(plan.delay_for_glyph(&layout, 4), Ok(Some(0.0)));
    }

    #[test]
    fn glyph_grouping_staggers_each_glyph_independently() {
        let plan =
            TextAnimationPlan::new(TextGrouping::Glyph, 10.0, StaggerDirection::Forward)
                .expect("valid plan");

        assert_eq!(plan.delay_for_glyph(&layout(), 4), Ok(Some(40.0)));
    }

    #[test]
    fn calculates_absolute_start_times_and_rejects_invalid_times() {
        let plan =
            TextAnimationPlan::new(TextGrouping::Word, 25.0, StaggerDirection::Forward)
                .expect("valid plan");
        let layout = layout();

        assert_eq!(
            plan.start_time_for_glyph(&layout, 4, 100.0),
            Ok(Some(125.0))
        );
        assert_eq!(
            plan.start_time_for_glyph(&layout, 4, f64::NAN),
            Err(TextAnimationError::InvalidStartTime)
        );
        let overflow_plan =
            TextAnimationPlan::new(TextGrouping::Word, f64::MAX, StaggerDirection::Forward)
                .expect("finite interval");
        assert_eq!(
            overflow_plan.start_time_for_glyph(&layout, 4, f64::MAX),
            Err(TextAnimationError::TimeOverflow)
        );
    }

    #[test]
    fn rejects_invalid_ranges_and_incomplete_groupings() {
        assert_eq!(
            GlyphRange::new(2, 2),
            Err(TextAnimationError::InvalidGlyphRange)
        );
        assert_eq!(
            TextLayout::new(
                4,
                vec![range(0, 2), range(3, 4)],
                vec![range(0, 4)],
                vec![range(0, 4)],
            ),
            Err(TextAnimationError::InvalidGrouping)
        );
    }

    #[test]
    fn rejects_non_finite_or_negative_intervals() {
        for interval in [f64::NAN, f64::INFINITY, -1.0] {
            assert_eq!(
                TextAnimationPlan::new(
                    TextGrouping::Glyph,
                    interval,
                    StaggerDirection::Forward
                ),
                Err(TextAnimationError::InvalidInterval)
            );
        }
    }

    #[test]
    fn out_of_range_glyphs_return_none_and_empty_text_is_supported() {
        let empty = TextLayout::new(0, Vec::new(), Vec::new(), Vec::new())
            .expect("empty text is valid");
        let plan =
            TextAnimationPlan::new(TextGrouping::Line, 10.0, StaggerDirection::Forward)
                .expect("valid plan");

        assert_eq!(plan.delay_for_glyph(&empty, 0), Ok(None));
        assert_eq!(plan.delay_for_glyph(&layout(), 6), Ok(None));
    }
}

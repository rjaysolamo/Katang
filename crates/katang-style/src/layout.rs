//! Typed, renderer-independent layout properties.
//!
//! These values describe layout intent. They do not calculate positions,
//! sizes, line breaks, or perform platform rendering.

use crate::{Length, LengthError};

/// Invalid layout property construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    /// A gap must not be negative.
    NegativeGap,
    /// A length could not be constructed.
    InvalidLength(LengthError),
}

impl From<LengthError> for LayoutError {
    fn from(error: LengthError) -> Self {
        Self::InvalidLength(error)
    }
}

/// A finite, non-negative layout gap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap(Length);

impl Gap {
    /// Creates a gap from a validated length.
    pub fn new(value: Length) -> Result<Self, LayoutError> {
        if value.value() < 0.0 {
            return Err(LayoutError::NegativeGap);
        }

        Ok(Self(value))
    }

    /// Returns the underlying length.
    #[must_use]
    pub const fn length(self) -> Length {
        self.0
    }
}

/// Main-axis direction for flex layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexDirection {
    /// Arrange items horizontally in logical start-to-end order.
    #[default]
    Row,
    /// Arrange items vertically in logical start-to-end order.
    Column,
    /// Arrange items horizontally in reverse order.
    RowReverse,
    /// Arrange items vertically in reverse order.
    ColumnReverse,
}

/// Whether flex items may continue onto additional lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexWrap {
    /// Keep all items on one line.
    #[default]
    NoWrap,
    /// Allow items to continue onto additional lines.
    Wrap,
    /// Allow additional lines in reverse cross-axis order.
    WrapReverse,
}

/// Alignment of items along the cross axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignItems {
    /// Align items to the cross-axis start.
    #[default]
    Start,
    /// Center items on the cross axis.
    Center,
    /// Align items to the cross-axis end.
    End,
    /// Stretch items across the available cross-axis space.
    Stretch,
    /// Align items using their text baselines.
    Baseline,
}

/// Distribution of items along the main axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JustifyContent {
    /// Pack items at the main-axis start.
    #[default]
    Start,
    /// Pack items at the center.
    Center,
    /// Pack items at the main-axis end.
    End,
    /// Distribute equal space between items.
    SpaceBetween,
    /// Distribute equal space around items.
    SpaceAround,
    /// Distribute equal space between and around items.
    SpaceEvenly,
}

/// Renderer-independent flex layout properties.
///
/// Unset properties are left to the renderer's defaults. This model does not
/// resolve constraints or calculate child positions and sizes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LayoutStyle {
    direction: Option<FlexDirection>,
    wrap: Option<FlexWrap>,
    align_items: Option<AlignItems>,
    justify_content: Option<JustifyContent>,
    gap: Option<Gap>,
    row_gap: Option<Gap>,
    column_gap: Option<Gap>,
}

impl LayoutStyle {
    /// Creates an empty layout style.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            direction: None,
            wrap: None,
            align_items: None,
            justify_content: None,
            gap: None,
            row_gap: None,
            column_gap: None,
        }
    }

    /// Overlays properties from another layout style onto this style.
    ///
    /// Values set in `overrides` take precedence. Properties absent from
    /// `overrides` retain their value from this style.
    #[must_use]
    pub const fn overlay(self, overrides: Self) -> Self {
        Self {
            direction: overrides.direction.or(self.direction),
            wrap: overrides.wrap.or(self.wrap),
            align_items: overrides.align_items.or(self.align_items),
            justify_content: overrides.justify_content.or(self.justify_content),
            gap: overrides.gap.or(self.gap),
            row_gap: overrides.row_gap.or(self.row_gap),
            column_gap: overrides.column_gap.or(self.column_gap),
        }
    }

    /// Sets the flex direction.
    #[must_use]
    pub const fn direction(mut self, value: FlexDirection) -> Self {
        self.direction = Some(value);
        self
    }

    /// Sets flex wrapping behavior.
    #[must_use]
    pub const fn wrap(mut self, value: FlexWrap) -> Self {
        self.wrap = Some(value);
        self
    }

    /// Sets cross-axis item alignment.
    #[must_use]
    pub const fn align_items(mut self, value: AlignItems) -> Self {
        self.align_items = Some(value);
        self
    }

    /// Sets main-axis item distribution.
    #[must_use]
    pub const fn justify_content(mut self, value: JustifyContent) -> Self {
        self.justify_content = Some(value);
        self
    }

    /// Sets the row and column gap.
    #[must_use]
    pub const fn gap(mut self, value: Gap) -> Self {
        self.gap = Some(value);
        self
    }

    /// Sets the gap between rows.
    #[must_use]
    pub const fn row_gap(mut self, value: Gap) -> Self {
        self.row_gap = Some(value);
        self
    }

    /// Sets the gap between columns.
    #[must_use]
    pub const fn column_gap(mut self, value: Gap) -> Self {
        self.column_gap = Some(value);
        self
    }

    /// Returns the flex direction override.
    #[must_use]
    pub const fn direction_value(&self) -> Option<FlexDirection> {
        self.direction
    }

    /// Returns the wrapping override.
    #[must_use]
    pub const fn wrap_value(&self) -> Option<FlexWrap> {
        self.wrap
    }

    /// Returns the item alignment override.
    #[must_use]
    pub const fn align_items_value(&self) -> Option<AlignItems> {
        self.align_items
    }

    /// Returns the main-axis distribution override.
    #[must_use]
    pub const fn justify_content_value(&self) -> Option<JustifyContent> {
        self.justify_content
    }

    /// Returns the shared gap override.
    #[must_use]
    pub const fn gap_value(&self) -> Option<Gap> {
        self.gap
    }

    /// Returns the row gap override.
    #[must_use]
    pub const fn row_gap_value(&self) -> Option<Gap> {
        self.row_gap
    }

    /// Returns the column gap override.
    #[must_use]
    pub const fn column_gap_value(&self) -> Option<Gap> {
        self.column_gap
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AlignItems, FlexDirection, FlexWrap, Gap, JustifyContent, LayoutError, LayoutStyle,
    };
    use crate::Length;

    #[test]
    fn rejects_negative_gaps() -> Result<(), LayoutError> {
        let negative = Length::px(-1.0)?;
        assert_eq!(Gap::new(negative), Err(LayoutError::NegativeGap));
        Ok(())
    }

    #[test]
    fn accepts_zero_and_positive_gaps() -> Result<(), LayoutError> {
        let zero = Gap::new(Length::px(0.0)?)?;
        let positive = Gap::new(Length::rem(1.0)?)?;
        assert_eq!(zero.length(), Length::px(0.0)?);
        assert_eq!(positive.length(), Length::rem(1.0)?);
        Ok(())
    }

    #[test]
    fn composes_typed_layout_properties() -> Result<(), LayoutError> {
        let row_gap = Gap::new(Length::px(8.0)?)?;
        let column_gap = Gap::new(Length::px(12.0)?)?;
        let layout = LayoutStyle::new()
            .direction(FlexDirection::Row)
            .wrap(FlexWrap::Wrap)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::SpaceBetween)
            .row_gap(row_gap)
            .column_gap(column_gap);

        assert_eq!(layout.direction_value(), Some(FlexDirection::Row));
        assert_eq!(layout.wrap_value(), Some(FlexWrap::Wrap));
        assert_eq!(layout.align_items_value(), Some(AlignItems::Center));
        assert_eq!(
            layout.justify_content_value(),
            Some(JustifyContent::SpaceBetween)
        );
        assert_eq!(layout.row_gap_value(), Some(row_gap));
        assert_eq!(layout.column_gap_value(), Some(column_gap));
        Ok(())
    }

    #[test]
    fn layout_overlay_replaces_only_properties_present_in_the_overlay() -> Result<(), LayoutError> {
        let base = LayoutStyle::new()
            .direction(FlexDirection::Column)
            .wrap(FlexWrap::NoWrap)
            .align_items(AlignItems::Start);
        let overlay = LayoutStyle::new()
            .direction(FlexDirection::Row)
            .justify_content(JustifyContent::SpaceBetween);
        let combined = base.overlay(overlay);

        assert_eq!(combined.direction_value(), Some(FlexDirection::Row));
        assert_eq!(combined.wrap_value(), Some(FlexWrap::NoWrap));
        assert_eq!(combined.align_items_value(), Some(AlignItems::Start));
        assert_eq!(
            combined.justify_content_value(),
            Some(JustifyContent::SpaceBetween)
        );
        Ok(())
    }

    #[test]
    fn empty_layout_has_no_overrides() {
        assert_eq!(LayoutStyle::new(), LayoutStyle::default());
        assert_eq!(LayoutStyle::new().gap_value(), None);
    }
}

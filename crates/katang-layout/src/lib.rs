#![forbid(unsafe_code)]
//! Deterministic, renderer-independent layout geometry.
//!
//! This crate consumes typed layout intent from [katang-style] and measured
//! child sizes. It calculates single-line row or column bounds; it does not
//! measure content, shape text, or render platform surfaces.
//!
//! # Layout flow
//!
//! 1. The host measures each child and supplies its size in logical pixels.
//! 2. The host builds a [`LayoutStyle`] using the typed properties from
//!    [katang-style].
//! 3. The host supplies inclusive container [`Constraints`].
//! 4. [`LinearLayout::layout`] returns the container size and one [`Bounds`]
//!    per input child, preserving input order.
//!
//! The host remains responsible for measurement, painting, clipping, and
//! applying the returned bounds to its own view or scene objects.
//!
//! # Supported behavior and limits
//!
//! The first implementation supports row and column directions (including
//! reverse placement), cross-axis start/center/end/stretch alignment, main-axis
//! justification, pixel gaps, and finite size constraints. Unset direction,
//! alignment, and justification use row, start, and start respectively.
//!
//! Wrapping and `Baseline` alignment are not implemented as text-baseline
//! geometry; wrapping requests return [`LayoutError::UnsupportedLayout`]. Gap
//! values in `rem` or percent units return [`LayoutError::UnsupportedGapUnit`].
//! Sizes and constraints must be finite and non-negative, and arithmetic
//! overflow is reported rather than returning non-finite bounds.
//!
//! # Example
//!
//! ```
//! # fn main() -> Result<(), katang_layout::LayoutError> {
//! use katang_layout::{Constraints, LinearLayout, Size};
//! use katang_style::{AlignItems, FlexDirection, LayoutStyle};
//!
//! let gap = Gap::new(Length::px(8.0)?)?;
//! let style = LayoutStyle::new()
//!     .direction(FlexDirection::Row)
//!     .align_items(AlignItems::Center)
//!     .gap(gap);
//! let measured = [Size::new(40.0, 20.0), Size::new(30.0, 10.0)];
//! let result = LinearLayout::layout(style, Constraints::unbounded(), &measured)
    .expect("valid measured sizes produce a layout");
//!
//! assert_eq!(result.size(), Size::new(70.0, 20.0));
//! assert_eq!(result.children()[1].x, 40.0);
//! # Ok(())
//! # }
//! ```
//!
//! [katang-style]: https://docs.rs/katang-style

use katang_style::{AlignItems, FlexDirection, FlexWrap, JustifyContent, LayoutStyle, LengthUnit};

/// A two-dimensional size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    /// Width in logical pixels.
    pub width: f64,
    /// Height in logical pixels.
    pub height: f64,
}

impl Size {
    /// Creates a size. Values are validated when used by layout.
    #[must_use]
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width >= 0.0 && self.height >= 0.0
    }
}

/// Inclusive minimum and maximum dimensions for a layout container.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constraints {
    /// Minimum permitted container size.
    pub min: Size,
    /// Maximum permitted container size.
    pub max: Size,
}

impl Constraints {
    /// Creates validated constraints.
    pub fn new(min: Size, max: Size) -> Result<Self, LayoutError> {
        if !min.is_valid() || !max.is_valid() {
            return Err(LayoutError::InvalidSize);
        }
        if min.width > max.width || min.height > max.height {
            return Err(LayoutError::InvalidConstraints);
        }
        Ok(Self { min, max })
    }

    /// Creates constraints with no finite upper bound.
    #[must_use]
    pub const fn unbounded() -> Self {
        Self {
            min: Size::new(0.0, 0.0),
            max: Size::new(f64::MAX, f64::MAX),
        }
    }

    fn constrain(self, size: Size) -> Size {
        Size::new(
            size.width.clamp(self.min.width, self.max.width),
            size.height.clamp(self.min.height, self.max.height),
        )
    }
}

/// A child rectangle in the container's top-left-origin coordinate space.
///
/// The rectangle is expressed in logical pixels. Its `x` and `y` values are
/// the top-left corner; `width` and `height` are the measured or stretched size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bounds {
    /// Left coordinate in logical pixels.
    pub x: f64,
    /// Top coordinate in logical pixels.
    pub y: f64,
    /// Width in logical pixels.
    pub width: f64,
    /// Height in logical pixels.
    pub height: f64,
}

/// A completed layout, preserving the input child order.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutResult {
    size: Size,
    children: Vec<Bounds>,
}

impl LayoutResult {
    /// Returns the resulting container size.
    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Returns child bounds in the same order as the measured input sizes.
    #[must_use]
    pub fn children(&self) -> &[Bounds] {
        &self.children
    }
}

/// Errors produced while validating or calculating layout geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    /// A size or measured child dimension is negative or non-finite.
    InvalidSize,
    /// Minimum constraints exceed maximum constraints.
    InvalidConstraints,
    /// A sum or coordinate exceeded the finite numeric range.
    Overflow,
    /// A gap uses a unit not supported by the current layout engine.
    UnsupportedGapUnit,
    /// The requested layout feature is not implemented yet.
    UnsupportedLayout,
}

/// Deterministic single-line row and column layout.
///
/// This type is stateless. Each call derives bounds only from its style,
/// constraints, and measured child sizes.
pub struct LinearLayout;

impl LinearLayout {
    /// Calculates child bounds using existing typed style intent.
    ///
    /// Natural main-axis size is the sum of child main-axis sizes and gaps.
    /// Natural cross-axis size is the largest child cross-axis size.
    /// Constraints clamp the natural container size. Wrapping is rejected
    /// rather than silently ignored.
    pub fn layout(
        style: LayoutStyle,
        constraints: Constraints,
        measured: &[Size],
    ) -> Result<LayoutResult, LayoutError> {
        if !constraints.min.is_valid()
            || !constraints.max.is_valid()
            || constraints.min.width > constraints.max.width
            || constraints.min.height > constraints.max.height
        {
            return Err(LayoutError::InvalidConstraints);
        }
        if measured.iter().any(|size| !size.is_valid()) {
            return Err(LayoutError::InvalidSize);
        }
        if matches!(
            style.wrap_value(),
            Some(FlexWrap::Wrap | FlexWrap::WrapReverse)
        ) {
            return Err(LayoutError::UnsupportedLayout);
        }

        let direction = style.direction_value().unwrap_or(FlexDirection::Row);
        let is_row = matches!(direction, FlexDirection::Row | FlexDirection::RowReverse);
        let reverse = matches!(
            direction,
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        );
        let (main_gap, _cross_gap) = resolve_gaps(style)?;
        let main_gap = if measured.len() < 2 { 0.0 } else { main_gap };
        let mut main_total = 0.0_f64;
        let mut cross_max = 0.0_f64;

        for size in measured {
            let (main, cross) = axes(*size, is_row);
            main_total = checked_add(main_total, main)?;
            cross_max = cross_max.max(cross);
        }
        let gap_total = main_gap * measured.len().saturating_sub(1) as f64;
        if !gap_total.is_finite() {
            return Err(LayoutError::Overflow);
        }
        main_total = checked_add(main_total, gap_total)?;
        let container = constraints.constrain(from_axes(main_total, cross_max, is_row));
        let container_main = axis(container, is_row);
        let container_cross = cross_axis(container, is_row);
        let free_main = container_main - main_total;
        let (leading, distributed_gap) = distribute(
            style.justify_content_value().unwrap_or_default(),
            free_main,
            main_gap,
            measured.len(),
        )?;
        let align = style.align_items_value().unwrap_or_default();
        let mut cursor = if reverse {
            container_main - leading
        } else {
            leading
        };
        let mut children = vec![Bounds::default(); measured.len()];

        for (index, size) in measured.iter().enumerate() {
            let (main, cross) = axes(*size, is_row);
            let main_position = if reverse {
                cursor = checked_add(cursor, -main)?;
                cursor
            } else {
                cursor
            };
            let cross_offset = match align {
                AlignItems::Start | AlignItems::Baseline | AlignItems::Stretch => 0.0,
                AlignItems::Center => (container_cross - cross) / 2.0,
                AlignItems::End => container_cross - cross,
            };
            let child_cross = if align == AlignItems::Stretch {
                container_cross
            } else {
                cross
            };
            children[index] = if is_row {
                Bounds {
                    x: main_position,
                    y: cross_offset,
                    width: main,
                    height: child_cross,
                }
            } else {
                Bounds {
                    x: cross_offset,
                    y: main_position,
                    width: child_cross,
                    height: main,
                }
            };
            if !reverse {
                cursor = checked_add(cursor, main)?;
            }
            if index + 1 < measured.len() {
                cursor = checked_add(
                    cursor,
                    if reverse {
                        -distributed_gap
                    } else {
                        distributed_gap
                    },
                )?;
            }
        }
        if children.iter().any(|bounds| {
            !bounds.x.is_finite()
                || !bounds.y.is_finite()
                || !bounds.width.is_finite()
                || !bounds.height.is_finite()
        }) {
            return Err(LayoutError::Overflow);
        }
        Ok(LayoutResult {
            size: container,
            children,
        })
    }
}

fn resolve_gaps(style: LayoutStyle) -> Result<(f64, f64), LayoutError> {
    let shared = style.gap_value().map(resolve_gap).transpose()?;
    let row = style
        .row_gap_value()
        .map(resolve_gap)
        .transpose()?
        .or(shared)
        .unwrap_or(0.0);
    let column = style
        .column_gap_value()
        .map(resolve_gap)
        .transpose()?
        .or(shared)
        .unwrap_or(0.0);
    Ok((column, row))
}

fn resolve_gap(gap: katang_style::Gap) -> Result<f64, LayoutError> {
    let length = gap.length();
    if length.unit() != LengthUnit::Px {
        return Err(LayoutError::UnsupportedGapUnit);
    }
    let value = length.value();
    if !value.is_finite() || value < 0.0 {
        return Err(LayoutError::InvalidSize);
    }
    Ok(value)
}

fn distribute(
    justify: JustifyContent,
    free: f64,
    gap: f64,
    count: usize,
) -> Result<(f64, f64), LayoutError> {
    if !free.is_finite() {
        return Err(LayoutError::Overflow);
    }
    if free <= 0.0 {
        return Ok((0.0, gap));
    }
    let (leading, extra) = match justify {
        JustifyContent::Start => (0.0, 0.0),
        JustifyContent::Center => (free / 2.0, 0.0),
        JustifyContent::End => (free, 0.0),
        JustifyContent::SpaceBetween if count > 1 => (0.0, free / (count - 1) as f64),
        JustifyContent::SpaceAround if count > 0 => {
            let each = free / count as f64;
            (each / 2.0, each)
        }
        JustifyContent::SpaceEvenly if count > 0 => {
            let each = free / (count + 1) as f64;
            (each, each)
        }
        _ => (0.0, 0.0),
    };
    let distributed = checked_add(gap, extra)?;
    if !leading.is_finite() {
        return Err(LayoutError::Overflow);
    }
    Ok((leading, distributed))
}

fn checked_add(left: f64, right: f64) -> Result<f64, LayoutError> {
    let result = left + right;
    if result.is_finite() {
        Ok(result)
    } else {
        Err(LayoutError::Overflow)
    }
}

fn axes(size: Size, row: bool) -> (f64, f64) {
    if row {
        (size.width, size.height)
    } else {
        (size.height, size.width)
    }
}

fn from_axes(main: f64, cross: f64, row: bool) -> Size {
    if row {
        Size::new(main, cross)
    } else {
        Size::new(cross, main)
    }
}

fn axis(size: Size, row: bool) -> f64 {
    if row {
        size.width
    } else {
        size.height
    }
}

fn cross_axis(size: Size, row: bool) -> f64 {
    if row {
        size.height
    } else {
        size.width
    }
}

#[cfg(test)]
mod tests {
    use super::{Bounds, Constraints, LayoutError, LinearLayout, Size};
    use katang_style::{
        AlignItems, FlexDirection, FlexWrap, Gap, JustifyContent, LayoutStyle, Length,
    };

    fn px(value: f64) -> Result<Gap, LayoutError> {
        let length = Length::px(value).map_err(|_| LayoutError::InvalidSize)?;
        Gap::new(length).map_err(|_| LayoutError::InvalidSize)
    }

    #[test]
    fn lays_out_row_children_in_input_order() -> Result<(), LayoutError> {
        let style = LayoutStyle::new()
            .direction(FlexDirection::Row)
            .gap(px(5.0)?);
        let result = LinearLayout::layout(
            style,
            Constraints::unbounded(),
            &[Size::new(10.0, 4.0), Size::new(20.0, 8.0)],
        )?;
        assert_eq!(result.size(), Size::new(35.0, 8.0));
        assert_eq!(
            result.children()[0],
            Bounds {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 4.0
            }
        );
        assert_eq!(result.children()[1].x, 15.0);
        Ok(())
    }

    #[test]
    fn centers_children_on_cross_axis() -> Result<(), LayoutError> {
        let constraints = Constraints::new(Size::new(0.0, 20.0), Size::new(100.0, 20.0))?;
        let result = LinearLayout::layout(
            LayoutStyle::new().align_items(AlignItems::Center),
            constraints,
            &[Size::new(10.0, 10.0)],
        )?;
        assert_eq!(result.children()[0].y, 5.0);
        Ok(())
    }

    #[test]
    fn distributes_space_between_children() -> Result<(), LayoutError> {
        let constraints = Constraints::new(Size::new(50.0, 10.0), Size::new(50.0, 10.0))?;
        let result = LinearLayout::layout(
            LayoutStyle::new().justify_content(JustifyContent::SpaceBetween),
            constraints,
            &[Size::new(10.0, 5.0), Size::new(10.0, 5.0)],
        )?;
        assert_eq!(result.children()[1].x, 40.0);
        Ok(())
    }

    #[test]
    fn reverses_row_placement_without_changing_input_identity() -> Result<(), LayoutError> {
        let result = LinearLayout::layout(
            LayoutStyle::new().direction(FlexDirection::RowReverse),
            Constraints::unbounded(),
            &[Size::new(10.0, 5.0), Size::new(20.0, 5.0)],
        )?;
        assert_eq!(result.children()[0].x, 20.0);
        assert_eq!(result.children()[1].x, 0.0);
        Ok(())
    }

    #[test]
    fn rejects_wrapping_until_multiline_geometry_is_supported() {
        assert_eq!(
            LinearLayout::layout(
                LayoutStyle::new().wrap(FlexWrap::Wrap),
                Constraints::unbounded(),
                &[Size::new(1.0, 1.0)],
            ),
            Err(LayoutError::UnsupportedLayout)
        );
    }

    #[test]
    fn rejects_non_finite_and_negative_dimensions() {
        assert_eq!(
            LinearLayout::layout(
                LayoutStyle::new(),
                Constraints::unbounded(),
                &[Size::new(f64::NAN, 1.0)],
            ),
            Err(LayoutError::InvalidSize)
        );
        assert_eq!(
            LinearLayout::layout(
                LayoutStyle::new(),
                Constraints::unbounded(),
                &[Size::new(-1.0, 1.0)],
            ),
            Err(LayoutError::InvalidSize)
        );
    }

    #[test]
    fn rejects_non_pixel_gap_units() -> Result<(), LayoutError> {
        let length = Length::rem(1.0).map_err(|_| LayoutError::InvalidSize)?;
        let gap = Gap::new(length).map_err(|_| LayoutError::InvalidSize)?;
        assert_eq!(
            LinearLayout::layout(LayoutStyle::new().gap(gap), Constraints::unbounded(), &[]),
            Err(LayoutError::UnsupportedGapUnit)
        );
        Ok(())
    }

    #[test]
    fn repeated_inputs_produce_identical_geometry() -> Result<(), LayoutError> {
        let style = LayoutStyle::new()
            .direction(FlexDirection::Column)
            .justify_content(JustifyContent::SpaceEvenly);
        let sizes = [Size::new(3.0, 4.0), Size::new(5.0, 6.0)];
        let first = LinearLayout::layout(style, Constraints::unbounded(), &sizes)?;
        let second = LinearLayout::layout(style, Constraints::unbounded(), &sizes)?;
        assert_eq!(first, second);
        Ok(())
    }

    #[test]
    fn keeps_start_alignment_when_children_exceed_maximum_size() -> Result<(), LayoutError> {
        let constraints = Constraints::new(Size::new(0.0, 0.0), Size::new(15.0, 10.0))?;
        let result = LinearLayout::layout(
            LayoutStyle::new().justify_content(JustifyContent::Center),
            constraints,
            &[Size::new(10.0, 5.0), Size::new(10.0, 5.0)],
        )?;
        assert_eq!(result.size(), Size::new(15.0, 5.0));
        assert_eq!(result.children()[0].x, 0.0);
        assert_eq!(result.children()[1].x, 10.0);
        Ok(())
    }

    #[test]
    fn rejects_main_axis_size_overflow() {
        assert_eq!(
            LinearLayout::layout(
                LayoutStyle::new(),
                Constraints::unbounded(),
                &[Size::new(f64::MAX, 1.0), Size::new(f64::MAX, 1.0)],
            ),
            Err(LayoutError::Overflow)
        );
    }

    #[test]
    fn rejects_invalid_constraints() {
        assert_eq!(
            Constraints::new(Size::new(10.0, 0.0), Size::new(5.0, 10.0)),
            Err(LayoutError::InvalidConstraints)
        );
    }
}

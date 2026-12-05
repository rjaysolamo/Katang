#![forbid(unsafe_code)]
//! Typed, renderer-independent styling primitives for Katang.
//!
//! This crate models values only; it does not parse CSS, calculate layout, or render.

use katang_visual::{Color, Opacity};

/// Units supported by a length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthUnit {
    /// Renderer-defined pixels.
    Px,
    /// Relative to the root font size.
    Rem,
    /// Relative to the containing block.
    Percent,
}

/// A finite numeric length and its unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Length {
    value: f64,
    unit: LengthUnit,
}

/// Invalid length construction errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthError {
    /// Values must be finite.
    NonFinite,
}

impl Length {
    /// Creates a finite length.
    pub fn new(value: f64, unit: LengthUnit) -> Result<Self, LengthError> {
        if !value.is_finite() {
            return Err(LengthError::NonFinite);
        }

        Ok(Self { value, unit })
    }

    /// Creates a pixel length.
    pub fn px(value: f64) -> Result<Self, LengthError> {
        Self::new(value, LengthUnit::Px)
    }

    /// Creates a root-em length.
    pub fn rem(value: f64) -> Result<Self, LengthError> {
        Self::new(value, LengthUnit::Rem)
    }

    /// Creates a percentage length.
    pub fn percent(value: f64) -> Result<Self, LengthError> {
        Self::new(value, LengthUnit::Percent)
    }

    /// Returns the numeric value.
    #[must_use]
    pub const fn value(self) -> f64 {
        self.value
    }

    /// Returns the unit.
    #[must_use]
    pub const fn unit(self) -> LengthUnit {
        self.unit
    }
}

/// Four-sided length values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edges {
    /// Top edge.
    pub top: Length,
    /// Right edge.
    pub right: Length,
    /// Bottom edge.
    pub bottom: Length,
    /// Left edge.
    pub left: Length,
}

impl Edges {
    /// Applies one length to all edges.
    #[must_use]
    pub const fn all(value: Length) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Applies one length vertically and another horizontally.
    #[must_use]
    pub const fn axes(vertical: Length, horizontal: Length) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    /// Creates values in top, right, bottom, left order.
    #[must_use]
    pub const fn new(top: Length, right: Length, bottom: Length, left: Length) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

/// Border drawing style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderStyle {
    /// No border.
    #[default]
    None,
    /// Continuous border.
    Solid,
    /// Dashed border.
    Dashed,
    /// Dotted border.
    Dotted,
}

/// Typed border properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    /// Thickness.
    pub width: Length,
    /// Color.
    pub color: Color,
    /// Drawing style.
    pub style: BorderStyle,
}

impl Border {
    /// Creates a border definition.
    #[must_use]
    pub const fn new(width: Length, color: Color, style: BorderStyle) -> Self {
        Self {
            width,
            color,
            style,
        }
    }
}

/// Display behavior requested from a renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    /// Renderer default.
    #[default]
    Default,
    /// Block box.
    Block,
    /// Inline box.
    Inline,
    /// Flex formatting context.
    Flex,
    /// Hidden from layout and painting.
    None,
}

/// A collection of typed, renderer-independent style properties.
///
/// Unset properties are left to renderer defaults. This type does not provide
/// cascading, inheritance, selectors, layout, or painting.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Style {
    background: Option<Color>,
    foreground: Option<Color>,
    width: Option<Length>,
    height: Option<Length>,
    min_width: Option<Length>,
    min_height: Option<Length>,
    max_width: Option<Length>,
    max_height: Option<Length>,
    padding: Option<Edges>,
    margin: Option<Edges>,
    border_radius: Option<Length>,
    border: Option<Border>,
    opacity: Option<Opacity>,
    display: Option<Display>,
}

impl Style {
    /// Creates an empty style.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            background: None,
            foreground: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            padding: None,
            margin: None,
            border_radius: None,
            border: None,
            opacity: None,
            display: None,
        }
    }

    /// Sets background color.
    #[must_use]
    pub const fn background(mut self, value: Color) -> Self {
        self.background = Some(value);
        self
    }

    /// Sets foreground color.
    #[must_use]
    pub const fn foreground(mut self, value: Color) -> Self {
        self.foreground = Some(value);
        self
    }

    /// Sets width.
    #[must_use]
    pub const fn width(mut self, value: Length) -> Self {
        self.width = Some(value);
        self
    }

    /// Sets height.
    #[must_use]
    pub const fn height(mut self, value: Length) -> Self {
        self.height = Some(value);
        self
    }

    /// Sets minimum width.
    #[must_use]
    pub const fn min_width(mut self, value: Length) -> Self {
        self.min_width = Some(value);
        self
    }

    /// Sets minimum height.
    #[must_use]
    pub const fn min_height(mut self, value: Length) -> Self {
        self.min_height = Some(value);
        self
    }

    /// Sets maximum width.
    #[must_use]
    pub const fn max_width(mut self, value: Length) -> Self {
        self.max_width = Some(value);
        self
    }

    /// Sets maximum height.
    #[must_use]
    pub const fn max_height(mut self, value: Length) -> Self {
        self.max_height = Some(value);
        self
    }

    /// Sets padding.
    #[must_use]
    pub const fn padding(mut self, value: Edges) -> Self {
        self.padding = Some(value);
        self
    }

    /// Sets margin.
    #[must_use]
    pub const fn margin(mut self, value: Edges) -> Self {
        self.margin = Some(value);
        self
    }

    /// Sets uniform border radius.
    #[must_use]
    pub const fn border_radius(mut self, value: Length) -> Self {
        self.border_radius = Some(value);
        self
    }

    /// Sets border.
    #[must_use]
    pub const fn border(mut self, value: Border) -> Self {
        self.border = Some(value);
        self
    }

    /// Sets opacity.
    #[must_use]
    pub const fn opacity(mut self, value: Opacity) -> Self {
        self.opacity = Some(value);
        self
    }

    /// Sets display behavior.
    #[must_use]
    pub const fn display(mut self, value: Display) -> Self {
        self.display = Some(value);
        self
    }

    /// Reads background color.
    #[must_use]
    pub const fn background_value(&self) -> Option<Color> {
        self.background
    }

    /// Reads foreground color.
    #[must_use]
    pub const fn foreground_value(&self) -> Option<Color> {
        self.foreground
    }

    /// Reads width.
    #[must_use]
    pub const fn width_value(&self) -> Option<Length> {
        self.width
    }

    /// Reads height.
    #[must_use]
    pub const fn height_value(&self) -> Option<Length> {
        self.height
    }

    /// Reads minimum width.
    #[must_use]
    pub const fn min_width_value(&self) -> Option<Length> {
        self.min_width
    }

    /// Reads minimum height.
    #[must_use]
    pub const fn min_height_value(&self) -> Option<Length> {
        self.min_height
    }

    /// Reads maximum width.
    #[must_use]
    pub const fn max_width_value(&self) -> Option<Length> {
        self.max_width
    }

    /// Reads maximum height.
    #[must_use]
    pub const fn max_height_value(&self) -> Option<Length> {
        self.max_height
    }

    /// Reads padding.
    #[must_use]
    pub const fn padding_value(&self) -> Option<Edges> {
        self.padding
    }

    /// Reads margin.
    #[must_use]
    pub const fn margin_value(&self) -> Option<Edges> {
        self.margin
    }

    /// Reads border radius.
    #[must_use]
    pub const fn border_radius_value(&self) -> Option<Length> {
        self.border_radius
    }

    /// Reads border.
    #[must_use]
    pub const fn border_value(&self) -> Option<Border> {
        self.border
    }

    /// Reads opacity.
    #[must_use]
    pub const fn opacity_value(&self) -> Option<Opacity> {
        self.opacity
    }

    /// Reads display behavior.
    #[must_use]
    pub const fn display_value(&self) -> Option<Display> {
        self.display
    }
}

#[cfg(test)]
mod tests {
    use super::{Border, BorderStyle, Display, Edges, Length, LengthError, LengthUnit, Style};
    use katang_visual::{Color, Opacity};

    #[test]
    fn rejects_non_finite_lengths() {
        assert_eq!(Length::px(f64::NAN), Err(LengthError::NonFinite));
        assert_eq!(Length::rem(f64::INFINITY), Err(LengthError::NonFinite));
        assert_eq!(
            Length::percent(f64::NEG_INFINITY),
            Err(LengthError::NonFinite)
        );
    }

    #[test]
    fn preserves_length_value_and_unit() -> Result<(), LengthError> {
        let length = Length::rem(1.25);
        assert_eq!(length?, Length::new(1.25, LengthUnit::Rem)?);
        Ok(())
    }

    #[test]
    fn builds_edge_groups() -> Result<(), LengthError> {
        let vertical = Length::px(8.0)?;
        let horizontal = Length::px(16.0)?;

        assert_eq!(Edges::all(vertical).left, vertical);
        assert_eq!(Edges::axes(vertical, horizontal).top, vertical);
        assert_eq!(Edges::axes(vertical, horizontal).right, horizontal);
        Ok(())
    }

    #[test]
    fn composes_typed_style_values() -> Result<(), LengthError> {
        let padding = Length::px(12.0)?;
        let radius = Length::rem(0.75)?;
        let border = Border::new(Length::px(1.0)?, Color::BLACK, BorderStyle::Solid);
        let style = Style::new()
            .background(Color::WHITE)
            .foreground(Color::BLACK)
            .padding(Edges::all(padding))
            .border_radius(radius)
            .border(border)
            .opacity(Opacity::new(0.8))
            .display(Display::Flex);

        assert_eq!(style.background_value(), Some(Color::WHITE));
        assert_eq!(style.padding_value(), Some(Edges::all(padding)));
        assert_eq!(style.border_value(), Some(border));
        assert_eq!(style.opacity_value(), Some(Opacity::new(0.8)));
        assert_eq!(style.display_value(), Some(Display::Flex));
        Ok(())
    }

    #[test]
    fn empty_style_has_no_overrides() {
        assert_eq!(Style::new(), Style::default());
        assert_eq!(Style::new().width_value(), None);
    }
}

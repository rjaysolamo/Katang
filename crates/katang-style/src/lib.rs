#![forbid(unsafe_code)]
//! Typed, renderer-independent styling primitives for Katang.
//!
//! This crate models values only; it does not parse CSS, calculate layout, or render.

use katang_visual::{Color, Opacity};

mod component;
mod layout;
mod responsive;
mod transition;

/// Reusable semantic style bundles for buttons, cards, and inputs.
///
/// These values describe appearance and state; they do not implement controls
/// or platform interaction behavior.
pub use component::{
    ButtonStyle, ButtonVariant, CardStyle, ComponentStyle, InputState, InputStyle,
};

/// Typed flex layout properties consumed by host layout implementations.
///
/// This crate defines the requested values; geometry calculation is provided
/// by `katang-layout`.
pub use layout::{
    AlignItems, FlexDirection, FlexWrap, Gap, JustifyContent, LayoutError, LayoutStyle,
};

/// Width-based responsive value selection.
///
/// The host supplies the available width; this API does not observe windows or
/// subscribe to resize events.
pub use responsive::{Breakpoint, Responsive, ResponsiveError};

/// Timestamp-driven transitions for typed style values.
///
/// Hosts own the monotonic clock and call the transition methods from their
/// frame loop.
pub use transition::{StyleTransition, TransitionError, TransitionSpec};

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

    /// Overlays properties from another style onto this style.
    ///
    /// Values set in `overrides` take precedence. Properties absent from
    /// `overrides` retain their value from this style.
    #[must_use]
    pub fn overlay(self, overrides: Self) -> Self {
        Self {
            background: overrides.background.or(self.background),
            foreground: overrides.foreground.or(self.foreground),
            width: overrides.width.or(self.width),
            height: overrides.height.or(self.height),
            min_width: overrides.min_width.or(self.min_width),
            min_height: overrides.min_height.or(self.min_height),
            max_width: overrides.max_width.or(self.max_width),
            max_height: overrides.max_height.or(self.max_height),
            padding: overrides.padding.or(self.padding),
            margin: overrides.margin.or(self.margin),
            border_radius: overrides.border_radius.or(self.border_radius),
            border: overrides.border.or(self.border),
            opacity: overrides.opacity.or(self.opacity),
            display: overrides.display.or(self.display),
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

/// Font weight values using the conventional 100–900 scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontWeight {
    /// Thin weight (100).
    Thin,
    /// Extra-light weight (200).
    ExtraLight,
    /// Light weight (300).
    Light,
    /// Normal weight (400).
    #[default]
    Normal,
    /// Medium weight (500).
    Medium,
    /// Semi-bold weight (600).
    SemiBold,
    /// Bold weight (700).
    Bold,
    /// Extra-bold weight (800).
    ExtraBold,
    /// Black weight (900).
    Black,
}

/// Font slant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontStyle {
    /// Upright text.
    #[default]
    Normal,
    /// Italic text.
    Italic,
}

/// Horizontal text alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    /// Align to the start edge.
    #[default]
    Start,
    /// Center text.
    Center,
    /// Align to the end edge.
    End,
    /// Distribute text across the available line width.
    Justify,
}

/// Renderer-independent text presentation properties.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextStyle {
    font_size: Option<Length>,
    font_weight: Option<FontWeight>,
    font_style: Option<FontStyle>,
    line_height: Option<Length>,
    letter_spacing: Option<Length>,
    color: Option<Color>,
    align: Option<TextAlign>,
}

impl TextStyle {
    /// Creates an empty text style.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            font_size: None,
            font_weight: None,
            font_style: None,
            line_height: None,
            letter_spacing: None,
            color: None,
            align: None,
        }
    }

    /// Overlays properties from another text style onto this style.
    ///
    /// Values set in `overrides` take precedence. Properties absent from
    /// `overrides` retain their value from this style.
    #[must_use]
    pub fn overlay(self, overrides: Self) -> Self {
        Self {
            font_size: overrides.font_size.or(self.font_size),
            font_weight: overrides.font_weight.or(self.font_weight),
            font_style: overrides.font_style.or(self.font_style),
            line_height: overrides.line_height.or(self.line_height),
            letter_spacing: overrides.letter_spacing.or(self.letter_spacing),
            color: overrides.color.or(self.color),
            align: overrides.align.or(self.align),
        }
    }

    /// Sets font size.
    #[must_use]
    pub const fn font_size(mut self, value: Length) -> Self {
        self.font_size = Some(value);
        self
    }

    /// Sets font weight.
    #[must_use]
    pub const fn font_weight(mut self, value: FontWeight) -> Self {
        self.font_weight = Some(value);
        self
    }

    /// Sets font style.
    #[must_use]
    pub const fn font_style(mut self, value: FontStyle) -> Self {
        self.font_style = Some(value);
        self
    }

    /// Sets line height.
    #[must_use]
    pub const fn line_height(mut self, value: Length) -> Self {
        self.line_height = Some(value);
        self
    }

    /// Sets letter spacing.
    #[must_use]
    pub const fn letter_spacing(mut self, value: Length) -> Self {
        self.letter_spacing = Some(value);
        self
    }

    /// Sets text color.
    #[must_use]
    pub const fn color(mut self, value: Color) -> Self {
        self.color = Some(value);
        self
    }

    /// Sets horizontal alignment.
    #[must_use]
    pub const fn align(mut self, value: TextAlign) -> Self {
        self.align = Some(value);
        self
    }

    /// Reads font size.
    #[must_use]
    pub const fn font_size_value(&self) -> Option<Length> {
        self.font_size
    }

    /// Reads font weight.
    #[must_use]
    pub const fn font_weight_value(&self) -> Option<FontWeight> {
        self.font_weight
    }

    /// Reads font style.
    #[must_use]
    pub const fn font_style_value(&self) -> Option<FontStyle> {
        self.font_style
    }

    /// Reads line height.
    #[must_use]
    pub const fn line_height_value(&self) -> Option<Length> {
        self.line_height
    }

    /// Reads letter spacing.
    #[must_use]
    pub const fn letter_spacing_value(&self) -> Option<Length> {
        self.letter_spacing
    }

    /// Reads text color.
    #[must_use]
    pub const fn color_value(&self) -> Option<Color> {
        self.color
    }

    /// Reads horizontal alignment.
    #[must_use]
    pub const fn align_value(&self) -> Option<TextAlign> {
        self.align
    }
}

/// Semantic color roles shared by components and renderers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorTokens {
    /// Primary action and emphasis color.
    pub primary: Color,
    /// Content placed on the primary color.
    pub on_primary: Color,
    /// Secondary action and emphasis color.
    pub secondary: Color,
    /// Content placed on the secondary color.
    pub on_secondary: Color,
    /// Application canvas color.
    pub background: Color,
    /// Content placed on the background.
    pub on_background: Color,
    /// Raised or grouped surface color.
    pub surface: Color,
    /// Content placed on a surface.
    pub on_surface: Color,
    /// De-emphasized content color.
    pub muted: Color,
    /// Divider and outline color.
    pub border: Color,
    /// Destructive or error color.
    pub danger: Color,
    /// Content placed on the danger color.
    pub on_danger: Color,
}

/// Selects a built-in theme palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeVariant {
    /// Light surfaces with dark foregrounds.
    #[default]
    Light,
    /// Dark surfaces with light foregrounds.
    Dark,
}

/// A renderer-independent semantic color theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Semantic color roles.
    pub colors: ColorTokens,
}

impl Theme {
    /// Creates a theme from application-defined semantic colors.
    #[must_use]
    pub const fn new(colors: ColorTokens) -> Self {
        Self { colors }
    }

    /// Returns the built-in light theme.
    #[must_use]
    pub fn light() -> Self {
        Self::new(ColorTokens {
            primary: Color::new(0.12, 0.30, 0.65, 1.0),
            on_primary: Color::WHITE,
            secondary: Color::new(0.25, 0.35, 0.45, 1.0),
            on_secondary: Color::WHITE,
            background: Color::new(0.97, 0.97, 0.98, 1.0),
            on_background: Color::new(0.08, 0.09, 0.11, 1.0),
            surface: Color::WHITE,
            on_surface: Color::new(0.08, 0.09, 0.11, 1.0),
            muted: Color::new(0.38, 0.41, 0.46, 1.0),
            border: Color::new(0.82, 0.84, 0.87, 1.0),
            danger: Color::new(0.72, 0.16, 0.18, 1.0),
            on_danger: Color::WHITE,
        })
    }

    /// Returns the built-in dark theme.
    #[must_use]
    pub fn dark() -> Self {
        Self::new(ColorTokens {
            primary: Color::new(0.55, 0.68, 1.0, 1.0),
            on_primary: Color::new(0.04, 0.09, 0.20, 1.0),
            secondary: Color::new(0.65, 0.72, 0.82, 1.0),
            on_secondary: Color::new(0.08, 0.11, 0.16, 1.0),
            background: Color::new(0.06, 0.07, 0.09, 1.0),
            on_background: Color::new(0.93, 0.94, 0.96, 1.0),
            surface: Color::new(0.10, 0.12, 0.15, 1.0),
            on_surface: Color::new(0.93, 0.94, 0.96, 1.0),
            muted: Color::new(0.63, 0.66, 0.71, 1.0),
            border: Color::new(0.25, 0.28, 0.33, 1.0),
            danger: Color::new(0.98, 0.52, 0.52, 1.0),
            on_danger: Color::new(0.20, 0.04, 0.04, 1.0),
        })
    }

    /// Returns the built-in theme for the selected variant.
    #[must_use]
    pub fn for_variant(variant: ThemeVariant) -> Self {
        match variant {
            ThemeVariant::Light => Self::light(),
            ThemeVariant::Dark => Self::dark(),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Border, BorderStyle, Display, Edges, FontStyle, FontWeight, Length, LengthError,
        LengthUnit, Style, TextAlign, TextStyle,
    };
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
    fn style_overlay_replaces_only_properties_present_in_the_overlay() -> Result<(), LengthError> {
        let base = Style::new()
            .background(Color::BLACK)
            .foreground(Color::WHITE)
            .width(Length::px(120.0)?)
            .display(Display::Block);
        let overlay = Style::new()
            .background(Color::WHITE)
            .height(Length::px(48.0)?)
            .display(Display::Flex);
        let combined = base.overlay(overlay);

        assert_eq!(combined.background_value(), Some(Color::WHITE));
        assert_eq!(combined.foreground_value(), Some(Color::WHITE));
        assert_eq!(combined.width_value(), Some(Length::px(120.0)?));
        assert_eq!(combined.height_value(), Some(Length::px(48.0)?));
        assert_eq!(combined.display_value(), Some(Display::Flex));
        Ok(())
    }

    #[test]
    fn text_style_overlay_preserves_unspecified_typography() -> Result<(), LengthError> {
        let base = TextStyle::new()
            .font_size(Length::rem(1.0)?)
            .font_weight(FontWeight::Normal)
            .color(Color::BLACK)
            .align(TextAlign::Start);
        let overlay = TextStyle::new()
            .font_weight(FontWeight::Bold)
            .color(Color::WHITE);
        let combined = base.overlay(overlay);

        assert_eq!(combined.font_size_value(), Some(Length::rem(1.0)?));
        assert_eq!(combined.font_weight_value(), Some(FontWeight::Bold));
        assert_eq!(combined.color_value(), Some(Color::WHITE));
        assert_eq!(combined.align_value(), Some(TextAlign::Start));
        Ok(())
    }

    #[test]
    fn empty_style_has_no_overrides() {
        assert_eq!(Style::new(), Style::default());
        assert_eq!(Style::new().width_value(), None);
    }

    #[test]
    fn built_in_themes_have_distinct_surface_and_text_colors() {
        let light = super::Theme::light();
        let dark = super::Theme::dark();

        assert_eq!(light.colors.background, Color::new(0.97, 0.97, 0.98, 1.0));
        assert_eq!(dark.colors.background, Color::new(0.06, 0.07, 0.09, 1.0));
        assert_ne!(light.colors.on_background, dark.colors.on_background);
        assert_eq!(super::Theme::default(), light);
    }

    #[test]
    fn theme_variant_selects_expected_palette() {
        assert_eq!(
            super::Theme::for_variant(super::ThemeVariant::Light),
            super::Theme::light()
        );
        assert_eq!(
            super::Theme::for_variant(super::ThemeVariant::Dark),
            super::Theme::dark()
        );
    }

    #[test]
    fn custom_theme_preserves_semantic_color_tokens() {
        let colors = super::ColorTokens {
            primary: Color::new(0.1, 0.2, 0.3, 1.0),
            on_primary: Color::WHITE,
            secondary: Color::new(0.2, 0.3, 0.4, 1.0),
            on_secondary: Color::WHITE,
            background: Color::BLACK,
            on_background: Color::WHITE,
            surface: Color::new(0.05, 0.05, 0.05, 1.0),
            on_surface: Color::WHITE,
            muted: Color::new(0.5, 0.5, 0.5, 1.0),
            border: Color::new(0.3, 0.3, 0.3, 1.0),
            danger: Color::new(0.8, 0.1, 0.1, 1.0),
            on_danger: Color::WHITE,
        };
        assert_eq!(super::Theme::new(colors).colors, colors);
    }

    #[test]
    fn composes_typed_text_style_values() -> Result<(), LengthError> {
        let text = TextStyle::new()
            .font_size(Length::rem(1.25)?)
            .font_weight(FontWeight::SemiBold)
            .font_style(FontStyle::Italic)
            .line_height(Length::rem(1.5)?)
            .letter_spacing(Length::px(0.2)?)
            .color(Color::BLACK)
            .align(TextAlign::Center);

        assert_eq!(text.font_size_value(), Some(Length::rem(1.25)?));
        assert_eq!(text.font_weight_value(), Some(FontWeight::SemiBold));
        assert_eq!(text.font_style_value(), Some(FontStyle::Italic));
        assert_eq!(text.line_height_value(), Some(Length::rem(1.5)?));
        assert_eq!(text.letter_spacing_value(), Some(Length::px(0.2)?));
        assert_eq!(text.color_value(), Some(Color::BLACK));
        assert_eq!(text.align_value(), Some(TextAlign::Center));
        Ok(())
    }

    #[test]
    fn empty_text_style_has_no_overrides() {
        assert_eq!(TextStyle::new(), TextStyle::default());
        assert_eq!(TextStyle::new().font_weight_value(), None);
    }
}

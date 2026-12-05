//! Reusable, renderer-independent component style bundles.
//!
//! Component styles group existing typed style, typography, and layout values.
//! Semantic variants and states describe intent; a host renderer decides how
//! those values map to its platform's controls and visual behavior.

use crate::{LayoutStyle, Style, TextStyle};

/// Semantic appearance requested for a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// Primary action.
    #[default]
    Primary,
    /// Secondary action.
    Secondary,
    /// Low-emphasis outlined action.
    Outline,
    /// Destructive action.
    Destructive,
}

/// Interaction or validation state requested for an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputState {
    /// Normal editable state.
    #[default]
    Default,
    /// Input currently has focus.
    Focused,
    /// Input is not interactive.
    Disabled,
    /// Input contains an invalid value.
    Error,
}

/// A reusable bundle of container, text, and layout properties.
///
/// Each part is optional so a component can inherit or defer unspecified
/// properties to its host renderer. This type does not merge styles, resolve
/// themes, or implement interaction behavior.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ComponentStyle {
    style: Option<Style>,
    text: Option<TextStyle>,
    layout: Option<LayoutStyle>,
}

impl ComponentStyle {
    /// Creates an empty component style bundle.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            style: None,
            text: None,
            layout: None,
        }
    }

    /// Sets the container style.
    #[must_use]
    pub const fn style(mut self, value: Style) -> Self {
        self.style = Some(value);
        self
    }

    /// Sets the text style.
    #[must_use]
    pub const fn text(mut self, value: TextStyle) -> Self {
        self.text = Some(value);
        self
    }

    /// Sets the layout style.
    #[must_use]
    pub const fn layout(mut self, value: LayoutStyle) -> Self {
        self.layout = Some(value);
        self
    }

    /// Overlays populated style groups and their properties onto this bundle.
    ///
    /// The current bundle is the base. Populated groups in `overrides`
    /// replace matching properties while preserving unspecified base values.
    #[must_use]
    pub fn overlay(self, overrides: Self) -> Self {
        Self {
            style: match (self.style, overrides.style) {
                (Some(base), Some(overlay)) => Some(base.overlay(overlay)),
                (Some(base), None) => Some(base),
                (None, Some(overlay)) => Some(overlay),
                (None, None) => None,
            },
            text: match (self.text, overrides.text) {
                (Some(base), Some(overlay)) => Some(base.overlay(overlay)),
                (Some(base), None) => Some(base),
                (None, Some(overlay)) => Some(overlay),
                (None, None) => None,
            },
            layout: match (self.layout, overrides.layout) {
                (Some(base), Some(overlay)) => Some(base.overlay(overlay)),
                (Some(base), None) => Some(base),
                (None, Some(overlay)) => Some(overlay),
                (None, None) => None,
            },
        }
    }

    /// Returns the container style, if configured.
    #[must_use]
    pub const fn style_value(&self) -> Option<Style> {
        self.style
    }

    /// Returns the text style, if configured.
    #[must_use]
    pub const fn text_value(&self) -> Option<TextStyle> {
        self.text
    }

    /// Returns the layout style, if configured.
    #[must_use]
    pub const fn layout_value(&self) -> Option<LayoutStyle> {
        self.layout
    }
}

/// A reusable button style with an explicit semantic variant.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ButtonStyle {
    variant: ButtonVariant,
    component: ComponentStyle,
}

impl ButtonStyle {
    /// Creates a button style bundle for the selected semantic variant.
    #[must_use]
    pub const fn new(variant: ButtonVariant, component: ComponentStyle) -> Self {
        Self { variant, component }
    }

    /// Returns the semantic variant.
    #[must_use]
    pub const fn variant(&self) -> ButtonVariant {
        self.variant
    }

    /// Returns the grouped button properties.
    #[must_use]
    pub const fn component(&self) -> &ComponentStyle {
        &self.component
    }
}

/// A reusable card style bundle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CardStyle {
    component: ComponentStyle,
}

impl CardStyle {
    /// Creates a card style bundle.
    #[must_use]
    pub const fn new(component: ComponentStyle) -> Self {
        Self { component }
    }

    /// Returns the grouped card properties.
    #[must_use]
    pub const fn component(&self) -> &ComponentStyle {
        &self.component
    }
}

/// A reusable input style with an explicit interaction or validation state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputStyle {
    state: InputState,
    component: ComponentStyle,
}

impl InputStyle {
    /// Creates an input style bundle for the selected state.
    #[must_use]
    pub const fn new(state: InputState, component: ComponentStyle) -> Self {
        Self { state, component }
    }

    /// Returns the input state.
    #[must_use]
    pub const fn state(&self) -> InputState {
        self.state
    }

    /// Returns the grouped input properties.
    #[must_use]
    pub const fn component(&self) -> &ComponentStyle {
        &self.component
    }
}

#[cfg(test)]
mod tests {
    use super::{ButtonStyle, ButtonVariant, CardStyle, ComponentStyle, InputState, InputStyle};
    use crate::{Display, FlexDirection, LayoutStyle, Style, TextAlign, TextStyle};

    #[test]
    fn composes_container_text_and_layout_styles() {
        let component = ComponentStyle::new()
            .style(Style::new().display(Display::Flex))
            .text(TextStyle::new().align(TextAlign::Center))
            .layout(LayoutStyle::new().direction(FlexDirection::Row));

        assert_eq!(
            component
                .style_value()
                .and_then(|style| style.display_value()),
            Some(Display::Flex)
        );
        assert_eq!(
            component.text_value().and_then(|text| text.align_value()),
            Some(TextAlign::Center)
        );
        assert_eq!(
            component
                .layout_value()
                .and_then(|layout| layout.direction_value()),
            Some(FlexDirection::Row)
        );
    }

    #[test]
    fn preserves_button_variant_and_component_properties() {
        let component = ComponentStyle::new().style(Style::new().display(Display::Block));
        let button = ButtonStyle::new(ButtonVariant::Destructive, component);

        assert_eq!(button.variant(), ButtonVariant::Destructive);
        assert_eq!(
            button
                .component()
                .style_value()
                .and_then(|style| style.display_value()),
            Some(Display::Block)
        );
    }

    #[test]
    fn card_retains_composed_component_properties() {
        let card = CardStyle::new(
            ComponentStyle::new().layout(LayoutStyle::new().direction(FlexDirection::Column)),
        );

        assert_eq!(
            card.component()
                .layout_value()
                .and_then(|layout| layout.direction_value()),
            Some(FlexDirection::Column)
        );
    }

    #[test]
    fn input_state_is_explicit_and_preserved() {
        let input = InputStyle::new(
            InputState::Error,
            ComponentStyle::new().text(TextStyle::new().align(TextAlign::Start)),
        );

        assert_eq!(input.state(), InputState::Error);
        assert_eq!(
            input
                .component()
                .text_value()
                .and_then(|text| text.align_value()),
            Some(TextAlign::Start)
        );
    }

    #[test]
    fn component_overlay_merges_groups_and_nested_properties() {
        let base = ComponentStyle::new()
            .style(
                Style::new()
                    .display(Display::Block)
                    .foreground(crate::Color::BLACK),
            )
            .text(TextStyle::new().align(TextAlign::Start));
        let overlay = ComponentStyle::new()
            .style(Style::new().display(Display::Flex))
            .layout(LayoutStyle::new().direction(FlexDirection::Row));
        let combined = base.overlay(overlay);

        assert_eq!(
            combined
                .style_value()
                .and_then(|style| style.display_value()),
            Some(Display::Flex)
        );
        assert_eq!(
            combined
                .style_value()
                .and_then(|style| style.foreground_value()),
            Some(crate::Color::BLACK)
        );
        assert_eq!(
            combined.text_value().and_then(|text| text.align_value()),
            Some(TextAlign::Start)
        );
        assert_eq!(
            combined
                .layout_value()
                .and_then(|layout| layout.direction_value()),
            Some(FlexDirection::Row)
        );
    }

    #[test]
    fn empty_component_overlay_preserves_the_base() {
        let base = ComponentStyle::new()
            .style(Style::new().display(Display::Flex))
            .text(TextStyle::new().align(TextAlign::Center));
        assert_eq!(base.overlay(ComponentStyle::new()), base);
    }

    #[test]
    fn empty_component_bundle_has_no_overrides() {
        assert_eq!(ComponentStyle::new(), ComponentStyle::default());
        assert_eq!(ComponentStyle::new().style_value(), None);
        assert_eq!(ComponentStyle::new().text_value(), None);
        assert_eq!(ComponentStyle::new().layout_value(), None);
        assert_eq!(ButtonStyle::default().variant(), ButtonVariant::Primary);
        assert_eq!(InputStyle::default().state(), InputState::Default);
    }
}

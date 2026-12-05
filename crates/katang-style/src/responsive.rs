//! Typed, renderer-independent responsive style values.
//!
//! A host supplies the available width in logical pixels. This module selects
//! a value from explicit width thresholds; it does not inspect a window,
//! create media queries, or perform layout.

/// Invalid responsive width or breakpoint construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponsiveError {
    /// A width must be finite.
    NonFiniteWidth,
    /// A width must not be negative.
    NegativeWidth,
    /// A breakpoint with the same minimum width already exists.
    DuplicateBreakpoint,
}

/// A minimum available width, measured in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breakpoint {
    min_width: f64,
}

impl Breakpoint {
    /// Creates a breakpoint at a finite, non-negative logical pixel width.
    pub fn new(min_width: f64) -> Result<Self, ResponsiveError> {
        if !min_width.is_finite() {
            return Err(ResponsiveError::NonFiniteWidth);
        }
        if min_width < 0.0 {
            return Err(ResponsiveError::NegativeWidth);
        }

        let min_width = if min_width == 0.0 { 0.0 } else { min_width };
        Ok(Self { min_width })
    }

    /// Returns the minimum available width in logical pixels.
    #[must_use]
    pub const fn min_width(self) -> f64 {
        self.min_width
    }
}

/// A base value with optional values selected at width breakpoints.
///
/// Breakpoints are kept in ascending order. At a given available width,
/// the value at the greatest breakpoint not exceeding that width is selected.
/// The base value is used when no breakpoint matches.
#[derive(Debug, Clone, PartialEq)]
pub struct Responsive<T> {
    base: T,
    overrides: Vec<(Breakpoint, T)>,
}

impl<T> Responsive<T> {
    /// Creates a responsive value with a base value and no overrides.
    #[must_use]
    pub const fn new(base: T) -> Self {
        Self {
            base,
            overrides: Vec::new(),
        }
    }

    /// Adds or inserts a value at a breakpoint.
    ///
    /// Breakpoints may be supplied in any order. Duplicate minimum widths
    /// are rejected rather than silently replacing an existing value.
    pub fn at(mut self, breakpoint: Breakpoint, value: T) -> Result<Self, ResponsiveError> {
        match self
            .overrides
            .binary_search_by(|(existing, _)| existing.min_width.total_cmp(&breakpoint.min_width))
        {
            Ok(_) => Err(ResponsiveError::DuplicateBreakpoint),
            Err(index) => {
                self.overrides.insert(index, (breakpoint, value));
                Ok(self)
            }
        }
    }

    /// Returns the base value.
    #[must_use]
    pub const fn base(&self) -> &T {
        &self.base
    }

    /// Returns the configured breakpoint overrides in ascending order.
    #[must_use]
    pub fn overrides(&self) -> &[(Breakpoint, T)] {
        &self.overrides
    }

    /// Resolves the value for an available logical pixel width.
    ///
    /// The host is responsible for supplying the width. This method only
    /// selects the matching value and does not measure or resize anything.
    pub fn resolve(&self, available_width: f64) -> Result<&T, ResponsiveError> {
        if !available_width.is_finite() {
            return Err(ResponsiveError::NonFiniteWidth);
        }
        if available_width < 0.0 {
            return Err(ResponsiveError::NegativeWidth);
        }

        let mut selected = &self.base;
        for (breakpoint, value) in &self.overrides {
            if breakpoint.min_width > available_width {
                break;
            }
            selected = value;
        }

        Ok(selected)
    }
}

#[cfg(test)]
mod tests {
    use super::{Breakpoint, Responsive, ResponsiveError};

    #[test]
    fn validates_breakpoint_widths() {
        assert_eq!(
            Breakpoint::new(f64::NAN),
            Err(ResponsiveError::NonFiniteWidth)
        );
        assert_eq!(
            Breakpoint::new(f64::INFINITY),
            Err(ResponsiveError::NonFiniteWidth)
        );
        assert_eq!(
            Breakpoint::new(-1.0),
            Err(ResponsiveError::NegativeWidth)
        );
        assert_eq!(Breakpoint::new(0.0).map(Breakpoint::min_width), Ok(0.0));
        assert_eq!(Breakpoint::new(-0.0), Breakpoint::new(0.0));
    }

    #[test]
    fn resolves_base_and_matching_values() -> Result<(), ResponsiveError> {
        let responsive = Responsive::new("compact")
            .at(Breakpoint::new(600.0)?, "medium")?
            .at(Breakpoint::new(900.0)?, "expanded")?;

        assert_eq!(responsive.resolve(320.0)?, &"compact");
        assert_eq!(responsive.resolve(600.0)?, &"medium");
        assert_eq!(responsive.resolve(899.0)?, &"medium");
        assert_eq!(responsive.resolve(900.0)?, &"expanded");
        Ok(())
    }

    #[test]
    fn sorts_breakpoints_independent_of_insertion_order() -> Result<(), ResponsiveError> {
        let responsive = Responsive::new(0)
            .at(Breakpoint::new(900.0)?, 2)?
            .at(Breakpoint::new(600.0)?, 1)?;

        assert_eq!(responsive.overrides()[0].0.min_width(), 600.0);
        assert_eq!(responsive.overrides()[1].0.min_width(), 900.0);
        assert_eq!(responsive.resolve(700.0)?, &1);
        Ok(())
    }

    #[test]
    fn rejects_duplicate_breakpoints() -> Result<(), ResponsiveError> {
        let responsive = Responsive::new("base").at(Breakpoint::new(600.0)?, "medium")?;
        assert_eq!(
            responsive.at(Breakpoint::new(600.0)?, "duplicate"),
            Err(ResponsiveError::DuplicateBreakpoint)
        );
        Ok(())
    }

    #[test]
    fn validates_available_width() -> Result<(), ResponsiveError> {
        let responsive = Responsive::new("base");
        assert_eq!(
            responsive.resolve(f64::NAN),
            Err(ResponsiveError::NonFiniteWidth)
        );
        assert_eq!(
            responsive.resolve(-1.0),
            Err(ResponsiveError::NegativeWidth)
        );
        Ok(())
    }

    #[test]
    fn supports_typed_style_values() -> Result<(), ResponsiveError> {
        use crate::{Display, FlexDirection, LayoutStyle, Style, TextAlign, TextStyle};

        let styles = Responsive::new(Style::new().display(Display::Block))
            .at(Breakpoint::new(600.0)?, Style::new().display(Display::Flex))?;
        let layouts = Responsive::new(LayoutStyle::new().direction(FlexDirection::Column))
            .at(
                Breakpoint::new(600.0)?,
                LayoutStyle::new().direction(FlexDirection::Row),
            )?;
        let typography = Responsive::new(TextStyle::new().align(TextAlign::Start))
            .at(
                Breakpoint::new(600.0)?,
                TextStyle::new().align(TextAlign::Center),
            )?;

        assert_eq!(styles.resolve(700.0)?.display_value(), Some(Display::Flex));
        assert_eq!(
            layouts.resolve(700.0)?.direction_value(),
            Some(FlexDirection::Row)
        );
        assert_eq!(
            typography.resolve(320.0)?.align_value(),
            Some(TextAlign::Start)
        );
        assert_eq!(
            typography.resolve(700.0)?.align_value(),
            Some(TextAlign::Center)
        );
        Ok(())
    }
}

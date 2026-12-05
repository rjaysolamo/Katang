//! Shared validation for renderer-independent geometry consumed by native backends.

use katang_render::Rect;

/// Returns whether a rectangle has finite coordinates and non-negative extents.
///
/// The sum checks reject finite inputs whose right or bottom edge overflows
/// to infinity, matching the Android GLES backend's uniform requirements.
pub(crate) fn is_valid_rect(rect: Rect) -> bool {
    rect.x.is_finite()
        && rect.y.is_finite()
        && rect.width.is_finite()
        && rect.height.is_finite()
        && rect.width >= 0.0
        && rect.height >= 0.0
        && (rect.x + rect.width).is_finite()
        && (rect.y + rect.height).is_finite()
}

#[cfg(test)]
mod tests {
    use super::is_valid_rect;
    use katang_render::Rect;

    #[test]
    fn accepts_finite_non_negative_rectangles() {
        assert!(is_valid_rect(Rect::new(-2.0, -3.0, 4.0, 5.0)));
        assert!(is_valid_rect(Rect::new(1.0, 2.0, 0.0, 0.0)));
    }

    #[test]
    fn rejects_non_finite_coordinates_and_extents() {
        assert!(!is_valid_rect(Rect::new(f64::NAN, 0.0, 1.0, 1.0)));
        assert!(!is_valid_rect(Rect::new(0.0, f64::INFINITY, 1.0, 1.0)));
        assert!(!is_valid_rect(Rect::new(0.0, 0.0, f64::NEG_INFINITY, 1.0)));
    }

    #[test]
    fn rejects_negative_extents_and_overflowing_edges() {
        assert!(!is_valid_rect(Rect::new(0.0, 0.0, -1.0, 1.0)));
        assert!(!is_valid_rect(Rect::new(0.0, 0.0, 1.0, -1.0)));
        assert!(!is_valid_rect(Rect::new(f64::MAX, 0.0, f64::MAX, 1.0)));
        assert!(!is_valid_rect(Rect::new(0.0, f64::MAX, 1.0, f64::MAX)));
    }
}

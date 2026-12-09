//! Shared validation for renderer-independent geometry consumed by native backends.

use katang_render::Rect;

#[cfg(any(target_os = "android", test))]
use katang_render::{Pixel, RenderSize};

#[cfg(any(target_os = "android", test))]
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

#[cfg(any(target_os = "android", test))]
pub(crate) fn decode_bottom_up_rgba(size: RenderSize, bytes: &[u8]) -> Option<Vec<Pixel>> {
    let pixel_count = (size.width as usize).checked_mul(size.height as usize)?;
    if bytes.len() != pixel_count.checked_mul(4)? {
        return None;
    }
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(pixel_count).ok()?;
    for top_y in 0..size.height as usize {
        let source_y = size.height as usize - 1 - top_y;
        for x in 0..size.width as usize {
            let offset = (source_y * size.width as usize + x) * 4;
            pixels.push(Pixel {
                red: bytes[offset],
                green: bytes[offset + 1],
                blue: bytes[offset + 2],
                alpha: bytes[offset + 3],
            });
        }
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::{decode_bottom_up_rgba, is_valid_rect};
    use katang_render::{Pixel, Rect, RenderSize};

    #[test]
    fn converts_bottom_up_readback_to_top_left_pixel_order() {
        let bytes = [
            0, 0, 255, 255, 0, 255, 0, 255, 255, 0, 0, 255, 255, 255, 255, 255,
        ];
        assert_eq!(
            decode_bottom_up_rgba(RenderSize::new(2, 2), &bytes),
            Some(vec![
                Pixel {
                    red: 255,
                    green: 0,
                    blue: 0,
                    alpha: 255,
                },
                Pixel {
                    red: 255,
                    green: 255,
                    blue: 255,
                    alpha: 255,
                },
                Pixel {
                    red: 0,
                    green: 0,
                    blue: 255,
                    alpha: 255,
                },
                Pixel {
                    red: 0,
                    green: 255,
                    blue: 0,
                    alpha: 255,
                },
            ])
        );
    }

    #[test]
    fn rejects_readback_buffers_with_incorrect_lengths() {
        assert_eq!(
            decode_bottom_up_rgba(RenderSize::new(1, 1), &[0, 0, 0]),
            None
        );
    }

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

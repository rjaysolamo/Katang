#![forbid(unsafe_code)]
//! Allocation-free easing functions.

/// Supported easing curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ease {
    /// Linear progression.
    Linear,
    /// Cubic ease-in.
    InCubic,
    /// Cubic ease-out.
    OutCubic,
    /// Cubic ease-in-out.
    InOutCubic,
    /// Exponential ease-out, with an exact endpoint.
    OutExpo,
}

impl Ease {
    /// Maps normalized progress to an eased value.
    ///
    /// Inputs are clamped to `0.0..=1.0`; non-finite inputs map to zero.
    #[must_use]
    pub fn sample(self, progress: f64) -> f64 {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => t,
            Self::InCubic => t * t * t,
            Self::OutCubic => 1.0 - (1.0 - t).powi(3),
            Self::InOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Self::OutExpo if t == 1.0 => 1.0,
            Self::OutExpo => 1.0 - 2.0_f64.powf(-10.0 * t),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Ease;

    #[test]
    fn curves_preserve_endpoints() {
        for ease in [
            Ease::Linear,
            Ease::InCubic,
            Ease::OutCubic,
            Ease::InOutCubic,
            Ease::OutExpo,
        ] {
            assert_eq!(ease.sample(0.0), 0.0);
            assert_eq!(ease.sample(1.0), 1.0);
        }
    }

    #[test]
    fn clamps_progress() {
        assert_eq!(Ease::Linear.sample(-1.0), 0.0);
        assert_eq!(Ease::Linear.sample(2.0), 1.0);
    }
}

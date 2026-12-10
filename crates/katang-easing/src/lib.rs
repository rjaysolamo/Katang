#![forbid(unsafe_code)]
//! Allocation-free easing functions for modern interface and motion design.
//!
//! [`Ease::sample`] accepts normalized raw progress and returns eased progress.
//! It clamps its input to `0.0..=1.0`; non-finite input maps to zero. Back,
//! elastic, and bounce curves can overshoot or reverse direction, so clamp the
//! resulting property value separately when the target property has strict
//! bounds (for example, opacity).
//!
//! ```
//! use katang_easing::Ease;
//!
//! let linear = Ease::Linear.sample(0.5);
//! let eased = Ease::OutCubic.sample(0.5);
//! assert_eq!(linear, 0.5);
//! assert_eq!(eased, 0.875);
//! ```

/// Supported easing curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ease {
    /// Linear progression.
    Linear,
    /// Quadratic ease-in.
    InQuad,
    /// Quadratic ease-out.
    OutQuad,
    /// Quadratic ease-in-out.
    InOutQuad,
    /// Cubic ease-in.
    InCubic,
    /// Cubic ease-out.
    OutCubic,
    /// Cubic ease-in-out.
    InOutCubic,
    /// Quartic ease-in.
    InQuart,
    /// Quartic ease-out.
    OutQuart,
    /// Quartic ease-in-out.
    InOutQuart,
    /// Sinusoidal ease-out.
    OutSine,
    /// Sinusoidal ease-in-out.
    InOutSine,
    /// Back ease-in with a small anticipation overshoot.
    InBack,
    /// Back ease-out with a small overshoot.
    OutBack,
    /// Back ease-in-out with anticipation and overshoot.
    InOutBack,
    /// Exponential ease-out, with an exact endpoint.
    OutExpo,
    /// Elastic ease-out, with exact endpoints.
    OutElastic,
    /// Bouncing ease-out.
    OutBounce,
}

impl Ease {
    /// Maps normalized progress to an eased value.
    ///
    /// Inputs are clamped to `0.0..=1.0`; non-finite inputs map to zero.
    /// Back, elastic, and bounce curves may intentionally overshoot or
    /// temporarily reverse direction. All curves preserve exact endpoints.
    #[must_use]
    pub fn sample(self, progress: f64) -> f64 {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Preserve endpoints exactly, including curves with floating-point
        // arithmetic whose formulas can otherwise produce 0.9999999999999998.
        if t == 0.0 || t == 1.0 {
            return t;
        }

        match self {
            Self::Linear => t,
            Self::InQuad => t * t,
            Self::OutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            Self::InOutQuad if t < 0.5 => 2.0 * t * t,
            Self::InOutQuad => 1.0 - (-2.0 * t + 2.0).powi(2) / 2.0,
            Self::InCubic => t * t * t,
            Self::OutCubic => 1.0 - (1.0 - t).powi(3),
            Self::InOutCubic if t < 0.5 => 4.0 * t * t * t,
            Self::InOutCubic => 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0,
            Self::InQuart => t.powi(4),
            Self::OutQuart => 1.0 - (1.0 - t).powi(4),
            Self::InOutQuart if t < 0.5 => 8.0 * t.powi(4),
            Self::InOutQuart => 1.0 - (-2.0 * t + 2.0).powi(4) / 2.0,
            Self::OutSine => (t * std::f64::consts::FRAC_PI_2).sin(),
            Self::InOutSine => -((std::f64::consts::PI * t).cos() - 1.0) / 2.0,
            Self::InBack => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                c3 * t.powi(3) - c1 * t.powi(2)
            }
            Self::OutBack => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
            Self::InOutBack => {
                let c2 = 1.70158 * 1.525;
                if t < 0.5 {
                    (2.0 * t).powi(2) * ((c2 + 1.0) * 2.0 * t - c2) / 2.0
                } else {
                    ((2.0 * t - 2.0).powi(2) * ((c2 + 1.0) * (t * 2.0 - 2.0) + c2) + 2.0) / 2.0
                }
            }
            Self::OutExpo => 1.0 - 2.0_f64.powf(-10.0 * t),
            Self::OutElastic => {
                let c4 = 2.0 * std::f64::consts::PI / 3.0;
                2.0_f64.powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
            }
            Self::OutBounce => bounce_out(t),
        }
    }
}

fn bounce_out(t: f64) -> f64 {
    let n1 = 7.5625;
    let d1 = 2.75;
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        let shifted = t - 1.5 / d1;
        n1 * shifted * shifted + 0.75
    } else if t < 2.5 / d1 {
        let shifted = t - 2.25 / d1;
        n1 * shifted * shifted + 0.9375
    } else {
        let shifted = t - 2.625 / d1;
        n1 * shifted * shifted + 0.984375
    }
}

#[cfg(test)]
mod tests {
    use super::Ease;

    const EASES: [Ease; 18] = [
        Ease::Linear,
        Ease::InQuad,
        Ease::OutQuad,
        Ease::InOutQuad,
        Ease::InCubic,
        Ease::OutCubic,
        Ease::InOutCubic,
        Ease::InQuart,
        Ease::OutQuart,
        Ease::InOutQuart,
        Ease::OutSine,
        Ease::InOutSine,
        Ease::InBack,
        Ease::OutBack,
        Ease::InOutBack,
        Ease::OutExpo,
        Ease::OutElastic,
        Ease::OutBounce,
    ];

    #[test]
    fn curves_preserve_endpoints() {
        for ease in EASES {
            assert_eq!(ease.sample(0.0), 0.0, "{ease:?} start");
            assert_eq!(ease.sample(1.0), 1.0, "{ease:?} end");
        }
    }

    #[test]
    fn clamps_progress() {
        for ease in EASES {
            assert_eq!(ease.sample(-1.0), 0.0, "{ease:?} lower bound");
            assert_eq!(ease.sample(2.0), 1.0, "{ease:?} upper bound");
            assert_eq!(ease.sample(f64::NAN), 0.0, "{ease:?} NaN");
        }
    }

    #[test]
    fn back_and_elastic_curves_can_overshoot() {
        assert!(Ease::OutBack.sample(0.7) > 1.0);
        assert!(Ease::OutElastic.sample(0.2) > 1.0);
    }

    #[test]
    fn bounce_curve_stays_in_unit_interval() {
        for step in 0..=100 {
            let value = Ease::OutBounce.sample(f64::from(step) / 100.0);
            assert!((0.0..=1.0).contains(&value));
        }
    }
}

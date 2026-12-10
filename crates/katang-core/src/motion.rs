//! Host-provided accessibility preferences and deterministic motion policy mapping.

/// Motion preference reported by the host application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionPreference {
    /// The host reports no reduced-motion preference.
    Full,
    /// The host reports that reduced motion should be preferred.
    Reduced,
}

/// Importance assigned to an individual animation by its application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionImportance {
    /// Motion required to communicate state or complete an essential task.
    Essential,
    /// Decorative motion that is not required to understand or use the interface.
    NonEssential,
}

/// Application-selected behavior when the host requests reduced motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReducedMotionBehavior {
    /// Reduce motion for essential and non-essential animations.
    ReduceAll,
    /// Preserve essential motion and reduce non-essential motion.
    ReduceNonEssential,
    /// Reduce essential motion and disable non-essential motion.
    DisableNonEssential,
}

/// Explicit application policy for resolving a host motion preference.
///
/// The host preference and this application policy are separate inputs.
/// KATANG does not detect operating-system settings or apply this policy
/// automatically; applications opt in by resolving it at their boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionPolicy {
    reduced_behavior: ReducedMotionBehavior,
}

impl MotionPolicy {
    /// Creates a policy for a host-provided reduced-motion preference.
    #[must_use]
    pub const fn new(reduced_behavior: ReducedMotionBehavior) -> Self {
        Self { reduced_behavior }
    }

    /// Resolves a host preference and animation importance into motion settings.
    ///
    /// Full motion preferences always produce unrestricted settings. Reduced
    /// preferences follow the behavior selected by the application.
    #[must_use]
    pub const fn resolve(
        self,
        preference: MotionPreference,
        importance: MotionImportance,
    ) -> MotionSettings {
        if matches!(preference, MotionPreference::Full) {
            return MotionSettings::FULL;
        }

        match (self.reduced_behavior, importance) {
            (ReducedMotionBehavior::ReduceAll, _) => MotionSettings::REDUCED,
            (ReducedMotionBehavior::ReduceNonEssential, MotionImportance::Essential) => {
                MotionSettings::FULL
            }
            (ReducedMotionBehavior::ReduceNonEssential, MotionImportance::NonEssential) => {
                MotionSettings::REDUCED
            }
            (ReducedMotionBehavior::DisableNonEssential, MotionImportance::Essential) => {
                MotionSettings::REDUCED
            }
            (ReducedMotionBehavior::DisableNonEssential, MotionImportance::NonEssential) => {
                MotionSettings::DISABLED
            }
        }
    }
}

/// Renderer-independent motion adjustments resolved by a motion policy.
///
/// These values describe how an application may adapt an animation. They do
/// not mutate animation configuration or change sampling semantics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionSettings {
    /// Whether the application should present this animation.
    pub enabled: bool,
    /// Multiplier for the animation's configured duration.
    pub duration_scale: f64,
    /// Multiplier for animated displacement or spatial amplitude.
    pub displacement_scale: f64,
    /// Whether the application should repeat the animation.
    pub allow_repetition: bool,
    /// Whether decorative effects should be included.
    pub allow_decorative_effects: bool,
}

impl MotionSettings {
    /// Unrestricted motion settings.
    pub const FULL: Self = Self {
        enabled: true,
        duration_scale: 1.0,
        displacement_scale: 1.0,
        allow_repetition: true,
        allow_decorative_effects: true,
    };

    /// Reduced motion settings with shorter, smaller, non-repeating movement.
    pub const REDUCED: Self = Self {
        enabled: true,
        duration_scale: 0.5,
        displacement_scale: 0.25,
        allow_repetition: false,
        allow_decorative_effects: false,
    };

    /// Settings that suppress an animation entirely.
    pub const DISABLED: Self = Self {
        enabled: false,
        duration_scale: 1.0,
        displacement_scale: 0.0,
        allow_repetition: false,
        allow_decorative_effects: false,
    };
}

#[cfg(test)]
mod tests {
    use super::{
        MotionImportance, MotionPolicy, MotionPreference, MotionSettings,
        ReducedMotionBehavior,
    };

    #[test]
    fn full_preference_preserves_existing_motion() {
        let policy = MotionPolicy::new(ReducedMotionBehavior::DisableNonEssential);
        assert_eq!(
            policy.resolve(MotionPreference::Full, MotionImportance::NonEssential),
            MotionSettings::FULL
        );
    }

    #[test]
    fn reduce_all_applies_to_essential_and_non_essential_motion() {
        let policy = MotionPolicy::new(ReducedMotionBehavior::ReduceAll);
        for importance in [MotionImportance::Essential, MotionImportance::NonEssential] {
            assert_eq!(
                policy.resolve(MotionPreference::Reduced, importance),
                MotionSettings::REDUCED
            );
        }
    }

    #[test]
    fn reduce_non_essential_preserves_essential_motion() {
        let policy = MotionPolicy::new(ReducedMotionBehavior::ReduceNonEssential);
        assert_eq!(
            policy.resolve(MotionPreference::Reduced, MotionImportance::Essential),
            MotionSettings::FULL
        );
        assert_eq!(
            policy.resolve(MotionPreference::Reduced, MotionImportance::NonEssential),
            MotionSettings::REDUCED
        );
    }

    #[test]
    fn disable_non_essential_suppresses_decorative_motion() {
        let policy = MotionPolicy::new(ReducedMotionBehavior::DisableNonEssential);
        assert_eq!(
            policy.resolve(MotionPreference::Reduced, MotionImportance::Essential),
            MotionSettings::REDUCED
        );
        assert_eq!(
            policy.resolve(MotionPreference::Reduced, MotionImportance::NonEssential),
            MotionSettings::DISABLED
        );
    }
}

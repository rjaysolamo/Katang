#![forbid(unsafe_code)]
//! Renderer-independent spatial types and interpolation for Katang.

use katang_interpolate::{Interpolate, lerp_f64};

/// Bounded, deterministic position constraint solving.
pub mod constraint;

/// Renderer-independent camera poses and view matrices.
pub mod camera;

/// Validated projection parameters and renderer-independent matrices.
pub mod projection;

/// Hierarchical scene graph primitives.
pub mod scene;

/// Named skeletal joints and deterministic pose evaluation.
pub mod skeleton;

/// A three-dimensional vector.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    /// X component.
    pub x: f64,
    /// Y component.
    pub y: f64,
    /// Z component.
    pub z: f64,
}

impl Vec3 {
    /// Creates a vector from its components.
    #[must_use]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Returns the vector length.
    #[must_use]
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// Returns the dot product.
    #[must_use]
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Returns a normalized vector, or zero for a zero/non-finite input.
    ///
    /// Scaling before computing the norm avoids overflow for large finite
    /// components and underflow for subnormal components.
    #[must_use]
    pub fn normalized(self) -> Self {
        let scale = self.x.abs().max(self.y.abs()).max(self.z.abs());
        if !scale.is_finite() || scale == 0.0 {
            return Self::default();
        }

        let x = self.x / scale;
        let y = self.y / scale;
        let z = self.z / scale;
        let length = (x * x + y * y + z * z).sqrt();
        if length.is_finite() && length > 0.0 {
            Self::new(x / length, y / length, z / length)
        } else {
            Self::default()
        }
    }

    /// Linearly interpolates between two vectors.
    #[must_use]
    pub fn lerp(self, to: Self, progress: f64) -> Self {
        Self::interpolate(self, to, progress)
    }

    /// Multiplies vector components independently.
    #[must_use]
    pub fn component_mul(self, other: Self) -> Self {
        Self::new(self.x * other.x, self.y * other.y, self.z * other.z)
    }

    /// Returns the cross product.
    #[must_use]
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    fn scale(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }
}

impl Interpolate for Vec3 {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        Self::new(
            lerp_f64(from.x, to.x, progress),
            lerp_f64(from.y, to.y, progress),
            lerp_f64(from.z, to.z, progress),
        )
    }
}

/// A unit quaternion representing a 3D rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
    /// X vector component.
    pub x: f64,
    /// Y vector component.
    pub y: f64,
    /// Z vector component.
    pub z: f64,
    /// W scalar component.
    pub w: f64,
}

impl Default for Quaternion {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Quaternion {
    /// The identity rotation.
    pub const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    /// Creates a quaternion and normalizes it.
    #[must_use]
    pub fn new(x: f64, y: f64, z: f64, w: f64) -> Self {
        Self { x, y, z, w }.normalized()
    }

    /// Creates a rotation from an axis and angle in radians.
    ///
    /// A zero or non-finite axis, or a non-finite angle, returns identity.
    #[must_use]
    pub fn from_axis_angle(axis: Vec3, angle_radians: f64) -> Self {
        let axis = axis.normalized();
        if axis == Vec3::default() || !angle_radians.is_finite() {
            return Self::IDENTITY;
        }
        let half = angle_radians * 0.5;
        let sine = half.sin();
        Self::new(axis.x * sine, axis.y * sine, axis.z * sine, half.cos())
    }

    /// Returns the normalized quaternion, or identity when it cannot be normalized.
    #[must_use]
    pub fn normalized(self) -> Self {
        // Scale first so squaring large finite components cannot overflow and
        // squaring tiny components cannot underflow to a false zero magnitude.
        let scale = self
            .x
            .abs()
            .max(self.y.abs())
            .max(self.z.abs())
            .max(self.w.abs());

        if !scale.is_finite() || scale == 0.0 {
            return Self::IDENTITY;
        }

        let x = self.x / scale;
        let y = self.y / scale;
        let z = self.z / scale;
        let w = self.w / scale;
        let length = (x * x + y * y + z * z + w * w).sqrt();

        if length.is_finite() && length > 0.0 {
            Self {
                x: x / length,
                y: y / length,
                z: z / length,
                w: w / length,
            }
        } else {
            Self::IDENTITY
        }
    }

    /// Combines a parent rotation with a child rotation. The child acts first.
    #[must_use]
    pub fn compose(self, other: Self) -> Self {
        let a = self.normalized();
        let b = other.normalized();
        Self::new(
            a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
            a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        )
    }

    /// Rotates a vector without applying translation or scale.
    #[must_use]
    pub fn rotate_vector(self, vector: Vec3) -> Vec3 {
        let rotation = self.normalized();
        let axis = Vec3::new(rotation.x, rotation.y, rotation.z);
        let scalar = rotation.w * rotation.w - axis.dot(axis);
        vector
            .scale(scalar)
            .add(axis.scale(2.0 * axis.dot(vector)))
            .add(axis.cross(vector).scale(2.0 * rotation.w))
    }

    /// Spherically interpolates rotations along the shortest arc.
    #[must_use]
    pub fn slerp(self, to: Self, progress: f64) -> Self {
        let from = self.normalized();
        let mut target = to.normalized();
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut dot = from.x * target.x + from.y * target.y + from.z * target.z + from.w * target.w;

        if dot < 0.0 {
            target = Self {
                x: -target.x,
                y: -target.y,
                z: -target.z,
                w: -target.w,
            };
            dot = -dot;
        }
        if dot > 0.9995 {
            return Self::new(
                from.x + (target.x - from.x) * t,
                from.y + (target.y - from.y) * t,
                from.z + (target.z - from.z) * t,
                from.w + (target.w - from.w) * t,
            );
        }

        let angle = dot.clamp(-1.0, 1.0).acos();
        let sine = angle.sin();
        if sine.abs() <= f64::EPSILON {
            return from;
        }
        let a = ((1.0 - t) * angle).sin() / sine;
        let b = (t * angle).sin() / sine;
        Self::new(
            from.x * a + target.x * b,
            from.y * a + target.y * b,
            from.z * a + target.z * b,
            from.w * a + target.w * b,
        )
    }
}

impl Interpolate for Quaternion {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        from.slerp(to, progress)
    }
}

/// A 3D transform composed of translation, rotation, and scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform3D {
    /// Position in 3D space.
    pub translation: Vec3,
    /// Orientation as a unit quaternion.
    pub rotation: Quaternion,
    /// Per-axis scale.
    pub scale: Vec3,
}

impl Default for Transform3D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform3D {
    /// The transform with zero translation, no rotation, and unit scale.
    pub const IDENTITY: Self = Self {
        translation: Vec3::new(0.0, 0.0, 0.0),
        rotation: Quaternion::IDENTITY,
        scale: Vec3::new(1.0, 1.0, 1.0),
    };

    /// Composes a child transform into this parent transform.
    ///
    /// The resulting translation is the parent's translation plus its
    /// rotation applied to the parent's scaled child translation. Rotations
    /// multiply parent-first, and scales multiply component-wise. This is the
    /// engine's TRS composition order and does not represent shear.
    #[must_use]
    pub fn compose(self, child: Self) -> Self {
        Self {
            translation: self.translation.add(
                self.rotation
                    .rotate_vector(self.scale.component_mul(child.translation)),
            ),
            rotation: self.rotation.compose(child.rotation),
            scale: self.scale.component_mul(child.scale),
        }
    }
}

impl Interpolate for Transform3D {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        Self {
            translation: Vec3::interpolate(from.translation, to.translation, progress),
            rotation: from.rotation.slerp(to.rotation, progress),
            scale: Vec3::interpolate(from.scale, to.scale, progress),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Quaternion, Transform3D, Vec3};
    use katang_interpolate::Interpolate;

    #[test]
    fn interpolates_three_dimensional_position_and_scale() {
        let value = Vec3::interpolate(Vec3::default(), Vec3::new(10.0, 20.0, 30.0), 0.5);
        assert_eq!(value, Vec3::new(5.0, 10.0, 15.0));
    }

    #[test]
    fn vector_normalization_handles_extreme_finite_magnitudes() {
        let large = Vec3::new(f64::MAX, f64::MAX, 0.0).normalized();
        let smallest = f64::from_bits(1);
        let subnormal = Vec3::new(smallest, smallest, 0.0).normalized();

        for vector in [large, subnormal] {
            assert!((vector.x - std::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-12);
            assert!((vector.y - std::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-12);
            assert_eq!(vector.z, 0.0);
        }
    }

    #[test]
    fn large_finite_axis_produces_a_valid_axis_angle_rotation() {
        let rotation =
            Quaternion::from_axis_angle(Vec3::new(0.0, 0.0, f64::MAX), std::f64::consts::FRAC_PI_2);
        let rotated = rotation.rotate_vector(Vec3::new(1.0, 0.0, 0.0));
        assert!(rotated.x.abs() < 1.0e-10);
        assert!((rotated.y - 1.0).abs() < 1.0e-10);
    }

    #[test]
    fn zero_axis_produces_identity_rotation() {
        assert_eq!(
            Quaternion::from_axis_angle(Vec3::default(), 1.0),
            Quaternion::IDENTITY
        );
    }

    #[test]
    fn quaternion_slerp_returns_normalized_rotation() {
        let end = Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), std::f64::consts::PI);
        let middle = Quaternion::IDENTITY.slerp(end, 0.5);
        let length =
            (middle.x * middle.x + middle.y * middle.y + middle.z * middle.z + middle.w * middle.w)
                .sqrt();
        assert!((length - 1.0).abs() < 1.0e-10);
    }

    #[test]
    fn quaternion_normalization_handles_extreme_finite_magnitudes() {
        let large = Quaternion::new(f64::MAX, f64::MAX, 0.0, 0.0);
        let small = Quaternion::new(f64::MIN_POSITIVE, f64::MIN_POSITIVE, 0.0, 0.0);

        for quaternion in [large, small] {
            assert!((quaternion.x - std::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-12);
            assert!((quaternion.y - std::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-12);
            assert_eq!(quaternion.z, 0.0);
            assert_eq!(quaternion.w, 0.0);
        }

        let rotated = large.rotate_vector(Vec3::new(1.0, 0.0, 0.0));
        assert!(rotated.x.is_finite());
        assert!(rotated.y.is_finite());
        assert!(rotated.z.is_finite());
        assert!((rotated.length() - 1.0).abs() < 1.0e-12);
    }

    #[test]
    fn quaternion_normalization_keeps_invalid_and_zero_inputs_safe() {
        assert_eq!(
            Quaternion::new(f64::NAN, 0.0, 0.0, 1.0),
            Quaternion::IDENTITY
        );
        assert_eq!(
            Quaternion::new(f64::INFINITY, 0.0, 0.0, 1.0),
            Quaternion::IDENTITY
        );
        assert_eq!(Quaternion::new(0.0, 0.0, 0.0, 0.0), Quaternion::IDENTITY);
    }

    #[test]
    fn quaternion_rotation_rotates_vectors() {
        let rotation =
            Quaternion::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2);
        let rotated = rotation.rotate_vector(Vec3::new(1.0, 0.0, 0.0));
        assert!(rotated.x.abs() < 1.0e-10);
        assert!((rotated.y - 1.0).abs() < 1.0e-10);
    }

    #[test]
    fn composes_parent_translation_rotation_and_scale() {
        let parent = Transform3D {
            translation: Vec3::new(10.0, 0.0, 0.0),
            rotation: Quaternion::from_axis_angle(
                Vec3::new(0.0, 0.0, 1.0),
                std::f64::consts::FRAC_PI_2,
            ),
            scale: Vec3::new(2.0, 2.0, 2.0),
        };
        let child = Transform3D {
            translation: Vec3::new(1.0, 0.0, 0.0),
            ..Transform3D::IDENTITY
        };
        let world = parent.compose(child);
        assert!((world.translation.x - 10.0).abs() < 1.0e-10);
        assert!((world.translation.y - 2.0).abs() < 1.0e-10);
        assert_eq!(world.scale, Vec3::new(2.0, 2.0, 2.0));
    }

    #[test]
    fn interpolates_complete_transform() {
        let from = Transform3D::IDENTITY;
        let to = Transform3D {
            translation: Vec3::new(10.0, 0.0, 0.0),
            rotation: Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), 1.0),
            scale: Vec3::new(2.0, 2.0, 2.0),
        };
        let middle = Transform3D::interpolate(from, to, 0.5);
        assert_eq!(middle.translation, Vec3::new(5.0, 0.0, 0.0));
        assert_eq!(middle.scale, Vec3::new(1.5, 1.5, 1.5));
    }
}

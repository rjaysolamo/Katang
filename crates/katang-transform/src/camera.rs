//! Renderer-independent camera view transforms.
//!
//! Cameras use a right-handed coordinate system and look along local negative
//! Z. View matrices use column-major storage and column vectors, matching the
//! matrix contract in the `projection` module.

use crate::projection::Mat4;
use crate::{Quaternion, Vec3};
use katang_interpolate::Interpolate;

/// Errors returned when a camera pose cannot produce a finite view matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraError {
    /// The camera position contains a non-finite component.
    NonFinitePosition,
    /// The camera orientation contains a non-finite component.
    NonFiniteOrientation,
    /// The camera orientation has zero or effectively zero magnitude.
    DegenerateOrientation,
    /// The view or view-projection matrix contains a non-finite coefficient.
    NumericalOverflow,
}

impl std::fmt::Display for CameraError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::NonFinitePosition => "camera position components must be finite",
            Self::NonFiniteOrientation => "camera orientation components must be finite",
            Self::DegenerateOrientation => "camera orientation must have non-zero magnitude",
            Self::NumericalOverflow => "camera matrix coefficients must be finite",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for CameraError {}

/// A validated camera pose that produces a world-to-camera view matrix.
///
/// The position is expressed in world space and the orientation rotates local
/// camera axes into world space. Camera scale is intentionally absent: view
/// transforms represent rigid camera poses, not scaled scene objects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraView {
    position: Vec3,
    orientation: Quaternion,
}

impl Interpolate for CameraView {
    fn interpolate(from: Self, to: Self, progress: f64) -> Self {
        let progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let interpolate_component = |start: f64, end: f64| {
            start * (1.0 - progress) + end * progress
        };

        Self {
            position: Vec3::new(
                interpolate_component(from.position.x, to.position.x),
                interpolate_component(from.position.y, to.position.y),
                interpolate_component(from.position.z, to.position.z),
            ),
            orientation: from.orientation.slerp(to.orientation, progress),
        }
    }
}

impl CameraView {
    /// Creates a camera view from a world-space position and orientation.
    ///
    /// The quaternion is normalized after its components are validated.
    pub fn new(position: Vec3, orientation: Quaternion) -> Result<Self, CameraError> {
        if ![position.x, position.y, position.z]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(CameraError::NonFinitePosition);
        }
        if ![orientation.x, orientation.y, orientation.z, orientation.w]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(CameraError::NonFiniteOrientation);
        }

        let magnitude = orientation
            .x
            .hypot(orientation.y)
            .hypot(orientation.z)
            .hypot(orientation.w);
        if !magnitude.is_finite() {
            return Err(CameraError::NumericalOverflow);
        }
        if magnitude <= f64::EPSILON {
            return Err(CameraError::DegenerateOrientation);
        }

        Ok(Self {
            position,
            orientation: Quaternion {
                x: orientation.x / magnitude,
                y: orientation.y / magnitude,
                z: orientation.z / magnitude,
                w: orientation.w / magnitude,
            },
        })
    }

    /// Returns the world-space camera position.
    #[must_use]
    pub const fn position(self) -> Vec3 {
        self.position
    }

    /// Returns the normalized camera orientation.
    #[must_use]
    pub const fn orientation(self) -> Quaternion {
        self.orientation
    }

    /// Builds the world-to-camera view matrix.
    ///
    /// The inverse camera rotation is applied before the inverse translation.
    /// Points in front of the camera have negative camera-space Z.
    pub fn matrix(self) -> Result<Mat4, CameraError> {
        let inverse_rotation = Quaternion {
            x: -self.orientation.x,
            y: -self.orientation.y,
            z: -self.orientation.z,
            w: self.orientation.w,
        };
        let right = inverse_rotation.rotate_vector(Vec3::new(1.0, 0.0, 0.0));
        let up = inverse_rotation.rotate_vector(Vec3::new(0.0, 1.0, 0.0));
        let back = inverse_rotation.rotate_vector(Vec3::new(0.0, 0.0, 1.0));

        let translation = [
            -right.dot(self.position),
            -up.dot(self.position),
            -back.dot(self.position),
        ];
        let matrix = Mat4::from_column_major([
            right.x,
            right.y,
            right.z,
            0.0,
            up.x,
            up.y,
            up.z,
            0.0,
            back.x,
            back.y,
            back.z,
            0.0,
            translation[0],
            translation[1],
            translation[2],
            1.0,
        ]);
        if matrix
            .as_column_major()
            .iter()
            .all(|value| value.is_finite())
        {
            Ok(matrix)
        } else {
            Err(CameraError::NumericalOverflow)
        }
    }

    /// Composes a projection matrix with this camera's view matrix.
    ///
    /// The result is `projection * view`, so world coordinates are first
    /// transformed into camera space and then into clip space.
    pub fn view_projection(self, projection: Mat4) -> Result<Mat4, CameraError> {
        let matrix = projection.multiply(self.matrix()?);
        if matrix
            .as_column_major()
            .iter()
            .all(|value| value.is_finite())
        {
            Ok(matrix)
        } else {
            Err(CameraError::NumericalOverflow)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CameraError, CameraView};
    use crate::projection::{ClipDepthRange, PerspectiveProjection};
    use crate::{Quaternion, Vec3};
    use katang_interpolate::Interpolate;

    fn camera(position: Vec3, orientation: Quaternion) -> CameraView {
        match CameraView::new(position, orientation) {
            Ok(value) => value,
            Err(error) => panic!("test camera should be valid: {error}"),
        }
    }

    #[test]
    fn identity_camera_has_identity_view_matrix() {
        assert_eq!(
            camera(Vec3::default(), Quaternion::IDENTITY)
                .matrix()
                .expect("identity view matrix"),
            crate::projection::Mat4::IDENTITY
        );
    }

    #[test]
    fn view_matrix_applies_inverse_camera_translation() {
        let view = camera(Vec3::new(0.0, 0.0, 5.0), Quaternion::IDENTITY)
            .matrix()
            .expect("translated view matrix");
        assert_eq!(
            view.transform_homogeneous([0.0, 0.0, 0.0, 1.0]),
            [0.0, 0.0, -5.0, 1.0]
        );
    }

    #[test]
    fn view_matrix_applies_inverse_camera_rotation() {
        let orientation =
            Quaternion::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), std::f64::consts::FRAC_PI_2);
        let view = camera(Vec3::default(), orientation)
            .matrix()
            .expect("rotated view matrix");
        let point = view.transform_homogeneous([-5.0, 0.0, 0.0, 1.0]);
        assert!(point[0].abs() < 1.0e-10);
        assert!(point[1].abs() < 1.0e-10);
        assert!((point[2] + 5.0).abs() < 1.0e-10);
    }

    #[test]
    fn view_projection_applies_view_before_projection() {
        let camera = camera(Vec3::new(0.0, 0.0, 5.0), Quaternion::IDENTITY);
        let projection = PerspectiveProjection::new(
            std::f64::consts::FRAC_PI_2,
            1.0,
            1.0,
            11.0,
            ClipDepthRange::ZeroToOne,
        )
        .expect("valid perspective projection")
        .matrix();
        let combined = camera
            .view_projection(projection)
            .expect("finite view-projection matrix");
        let clip = combined.transform_homogeneous([0.0, 0.0, 0.0, 1.0]);
        assert!((clip[2] / clip[3] - 0.88).abs() < 1.0e-12);
    }

    #[test]
    fn normalizes_camera_orientation() {
        let view = camera(
            Vec3::default(),
            Quaternion {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 2.0,
            },
        );
        assert_eq!(view.orientation(), Quaternion::IDENTITY);
    }

    #[test]
    fn rejects_invalid_camera_pose_values() {
        assert_eq!(
            CameraView::new(Vec3::new(f64::NAN, 0.0, 0.0), Quaternion::IDENTITY),
            Err(CameraError::NonFinitePosition)
        );
        assert_eq!(
            CameraView::new(
                Vec3::default(),
                Quaternion {
                    x: f64::INFINITY,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                }
            ),
            Err(CameraError::NonFiniteOrientation)
        );
        assert_eq!(
            CameraView::new(
                Vec3::default(),
                Quaternion {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 0.0,
                }
            ),
            Err(CameraError::DegenerateOrientation)
        );
    }

    #[test]
    fn interpolates_camera_position_and_orientation() {
        let from = camera(Vec3::default(), Quaternion::IDENTITY);
        let to = camera(
            Vec3::new(10.0, 20.0, 30.0),
            Quaternion::from_axis_angle(
                Vec3::new(0.0, 1.0, 0.0),
                std::f64::consts::PI,
            ),
        );
        let middle = CameraView::interpolate(from, to, 0.5);

        assert_eq!(middle.position(), Vec3::new(5.0, 10.0, 15.0));
        let rotated = middle.orientation().rotate_vector(Vec3::new(0.0, 0.0, -1.0));
        assert!((rotated.x.abs() - 1.0).abs() < 1.0e-10);
        assert!(rotated.y.abs() < 1.0e-10);
        assert!(rotated.z.abs() < 1.0e-10);
    }

    #[test]
    fn camera_interpolation_avoids_subtraction_overflow() {
        let from = camera(Vec3::new(-f64::MAX, 0.0, 0.0), Quaternion::IDENTITY);
        let to = camera(Vec3::new(f64::MAX, 0.0, 0.0), Quaternion::IDENTITY);

        assert_eq!(
            CameraView::interpolate(from, to, 0.5).position(),
            Vec3::default()
        );
    }

    #[test]
    fn non_finite_camera_interpolation_progress_returns_start() {
        let from = camera(Vec3::new(1.0, 2.0, 3.0), Quaternion::IDENTITY);
        let to = camera(Vec3::new(4.0, 5.0, 6.0), Quaternion::IDENTITY);

        assert_eq!(CameraView::interpolate(from, to, f64::NAN), from);
    }

    #[test]
    fn rejects_orientation_magnitude_overflow() {
        let orientation = Quaternion {
            x: f64::MAX,
            y: f64::MAX,
            z: f64::MAX,
            w: f64::MAX,
        };

        assert_eq!(
            CameraView::new(Vec3::default(), orientation),
            Err(CameraError::NumericalOverflow)
        );
    }

    #[test]
    fn rejects_view_matrix_overflow() {
        let orientation =
            Quaternion::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_4);
        let view = camera(Vec3::new(f64::MAX, f64::MAX, f64::MAX), orientation);
        assert_eq!(view.matrix(), Err(CameraError::NumericalOverflow));
    }
}

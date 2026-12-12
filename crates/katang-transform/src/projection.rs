//! Renderer-independent projection matrices and validated projection parameters.
//!
//! Matrices use column-major storage and column vectors. Multiplication is
//! written in application order: projection.multiply(view) applies the
//! view matrix first, then the projection matrix. The camera convention is
//! right-handed, with cameras looking along negative Z. Orthographic depth
//! can target either the zero-to-one or negative-one-to-one clip interval.

/// Clip-space depth interval used by a projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipDepthRange {
    /// Near maps to 0 and far maps to 1.
    ZeroToOne,
    /// Near maps to -1 and far maps to 1.
    NegativeOneToOne,
}

/// A 4 by 4 matrix stored as sixteen column-major values.
///
/// Vectors are treated as columns. Consequently, a.multiply(b) applies
/// b before a. This convention is independent of any graphics API.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4 {
    elements: [f64; 16],
}

impl Mat4 {
    /// The identity matrix.
    pub const IDENTITY: Self = Self {
        elements: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    };

    /// Creates a matrix from column-major elements.
    #[must_use]
    pub const fn from_column_major(elements: [f64; 16]) -> Self {
        Self { elements }
    }

    /// Returns the matrix elements in column-major order.
    #[must_use]
    pub const fn as_column_major(&self) -> &[f64; 16] {
        &self.elements
    }

    /// Multiplies this matrix by another matrix.
    ///
    /// The returned matrix applies other first and self second.
    #[must_use]
    pub fn multiply(self, other: Self) -> Self {
        let mut elements = [0.0; 16];
        for (column, output_column) in elements.chunks_exact_mut(4).enumerate() {
            let offset = column * 4;
            for (row, output) in output_column.iter_mut().enumerate() {
                *output = self.elements[row] * other.elements[offset]
                    + self.elements[4 + row] * other.elements[offset + 1]
                    + self.elements[8 + row] * other.elements[offset + 2]
                    + self.elements[12 + row] * other.elements[offset + 3];
            }
        }
        Self { elements }
    }

    /// Transforms a homogeneous column vector [x, y, z, w].
    #[must_use]
    pub fn transform_homogeneous(self, vector: [f64; 4]) -> [f64; 4] {
        let [x, y, z, w] = vector;
        let mut result = [0.0; 4];
        for (row, output) in result.iter_mut().enumerate() {
            *output = self.elements[row] * x
                + self.elements[4 + row] * y
                + self.elements[8 + row] * z
                + self.elements[12 + row] * w;
        }
        result
    }
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Errors returned when projection parameters are invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionError {
    /// One or more parameters are not finite.
    NonFiniteParameter,
    /// The right bound must be greater than the left bound.
    InvalidHorizontalBounds,
    /// The top bound must be greater than the bottom bound.
    InvalidVerticalBounds,
    /// Near must be positive and far must be greater than near.
    InvalidDepthRange,
    /// The vertical field of view must be between zero and PI radians.
    InvalidFieldOfView,
    /// The aspect ratio must be positive.
    InvalidAspectRatio,
    /// Valid parameters produced a non-finite matrix coefficient.
    NumericalOverflow,
}

impl std::fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::NonFiniteParameter => "projection parameters must be finite",
            Self::InvalidHorizontalBounds => "right must be greater than left",
            Self::InvalidVerticalBounds => "top must be greater than bottom",
            Self::InvalidDepthRange => "near must be positive and far must be greater than near",
            Self::InvalidFieldOfView => {
                "vertical field of view must be between zero and PI radians"
            }
            Self::InvalidAspectRatio => "aspect ratio must be positive",
            Self::NumericalOverflow => "projection matrix coefficients must be finite",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for ProjectionError {}

/// An orthographic projection volume in right-handed camera space.
///
/// Camera space looks along negative Z. The horizontal and vertical bounds
/// describe the visible rectangle at every depth. Near and far are positive
/// distances from the camera; points at camera-space Z values -near and
/// -far map to the selected clip-space depth interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrthographicProjection {
    left: f64,
    right: f64,
    bottom: f64,
    top: f64,
    near: f64,
    far: f64,
    depth_range: ClipDepthRange,
}

impl OrthographicProjection {
    /// Creates a validated orthographic projection.
    pub fn new(
        left: f64,
        right: f64,
        bottom: f64,
        top: f64,
        near: f64,
        far: f64,
        depth_range: ClipDepthRange,
    ) -> Result<Self, ProjectionError> {
        if ![left, right, bottom, top, near, far]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(ProjectionError::NonFiniteParameter);
        }
        if right <= left || !(right - left).is_finite() {
            return Err(ProjectionError::InvalidHorizontalBounds);
        }
        if top <= bottom || !(top - bottom).is_finite() {
            return Err(ProjectionError::InvalidVerticalBounds);
        }
        if near <= 0.0
            || far <= near
            || !(far - near).is_finite()
            || (depth_range == ClipDepthRange::NegativeOneToOne && !(far + near).is_finite())
        {
            return Err(ProjectionError::InvalidDepthRange);
        }

        let projection = Self {
            left,
            right,
            bottom,
            top,
            near,
            far,
            depth_range,
        };

        if projection
            .matrix()
            .as_column_major()
            .iter()
            .all(|value| value.is_finite())
        {
            Ok(projection)
        } else {
            Err(ProjectionError::NumericalOverflow)
        }
    }

    /// Returns the clip-space depth interval.
    #[must_use]
    pub const fn depth_range(self) -> ClipDepthRange {
        self.depth_range
    }

    /// Builds the projection matrix.
    #[must_use]
    pub fn matrix(self) -> Mat4 {
        let width = self.right - self.left;
        let height = self.top - self.bottom;
        let depth = self.near - self.far;
        let (depth_scale, depth_offset) = match self.depth_range {
            ClipDepthRange::ZeroToOne => (1.0 / depth, self.near / depth),
            ClipDepthRange::NegativeOneToOne => (2.0 / depth, (self.far + self.near) / depth),
        };

        Mat4::from_column_major([
            2.0 / width,
            0.0,
            0.0,
            0.0,
            0.0,
            2.0 / height,
            0.0,
            0.0,
            0.0,
            0.0,
            depth_scale,
            0.0,
            -(self.right / width + self.left / width),
            -(self.top / height + self.bottom / height),
            depth_offset,
            1.0,
        ])
    }
}

/// A perspective projection defined by a vertical field of view and aspect ratio.
///
/// The camera convention is right-handed and looks along negative Z. The
/// vertical field of view is measured in radians; aspect ratio is width /
/// height. Near and far are positive camera-space distances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerspectiveProjection {
    fov_y_radians: f64,
    aspect_ratio: f64,
    near: f64,
    far: f64,
    depth_range: ClipDepthRange,
}

impl PerspectiveProjection {
    /// Creates a validated perspective projection.
    pub fn new(
        fov_y_radians: f64,
        aspect_ratio: f64,
        near: f64,
        far: f64,
        depth_range: ClipDepthRange,
    ) -> Result<Self, ProjectionError> {
        if ![fov_y_radians, aspect_ratio, near, far]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(ProjectionError::NonFiniteParameter);
        }
        if fov_y_radians <= 0.0 || fov_y_radians >= std::f64::consts::PI {
            return Err(ProjectionError::InvalidFieldOfView);
        }
        if aspect_ratio <= 0.0 {
            return Err(ProjectionError::InvalidAspectRatio);
        }
        if near <= 0.0 || far <= near || !(far - near).is_finite() {
            return Err(ProjectionError::InvalidDepthRange);
        }
        if depth_range == ClipDepthRange::NegativeOneToOne && !(far + near).is_finite() {
            return Err(ProjectionError::InvalidDepthRange);
        }

        let focal_length = 1.0 / (fov_y_radians * 0.5).tan();
        let depth = near - far;
        let depth_scale = match depth_range {
            ClipDepthRange::ZeroToOne => far / depth,
            ClipDepthRange::NegativeOneToOne => (far + near) / depth,
        };
        let depth_offset = match depth_range {
            ClipDepthRange::ZeroToOne => depth_scale * near,
            ClipDepthRange::NegativeOneToOne => 2.0 * (near * (far / depth)),
        };
        if ![
            focal_length,
            focal_length / aspect_ratio,
            depth_scale,
            depth_offset,
        ]
        .into_iter()
        .all(f64::is_finite)
        {
            return Err(ProjectionError::NumericalOverflow);
        }

        Ok(Self {
            fov_y_radians,
            aspect_ratio,
            near,
            far,
            depth_range,
        })
    }

    /// Returns the vertical field of view in radians.
    #[must_use]
    pub const fn fov_y_radians(self) -> f64 {
        self.fov_y_radians
    }

    /// Returns the width-to-height aspect ratio.
    #[must_use]
    pub const fn aspect_ratio(self) -> f64 {
        self.aspect_ratio
    }

    /// Returns the clip-space depth interval.
    #[must_use]
    pub const fn depth_range(self) -> ClipDepthRange {
        self.depth_range
    }

    /// Builds the right-handed perspective projection matrix.
    #[must_use]
    pub fn matrix(self) -> Mat4 {
        let focal_length = 1.0 / (self.fov_y_radians * 0.5).tan();
        let depth = self.near - self.far;
        let depth_scale = match self.depth_range {
            ClipDepthRange::ZeroToOne => self.far / depth,
            ClipDepthRange::NegativeOneToOne => (self.far + self.near) / depth,
        };
        let depth_offset = match self.depth_range {
            ClipDepthRange::ZeroToOne => depth_scale * self.near,
            ClipDepthRange::NegativeOneToOne => 2.0 * (self.near * (self.far / depth)),
        };

        Mat4::from_column_major([
            focal_length / self.aspect_ratio,
            0.0,
            0.0,
            0.0,
            0.0,
            focal_length,
            0.0,
            0.0,
            0.0,
            0.0,
            depth_scale,
            -1.0,
            0.0,
            0.0,
            depth_offset,
            0.0,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ClipDepthRange, Mat4, OrthographicProjection, PerspectiveProjection, ProjectionError,
    };

    fn projection(depth_range: ClipDepthRange) -> OrthographicProjection {
        match OrthographicProjection::new(-2.0, 2.0, -1.0, 1.0, 1.0, 11.0, depth_range) {
            Ok(value) => value,
            Err(error) => panic!("test projection should be valid: {error}"),
        }
    }

    #[test]
    fn identity_matrix_preserves_homogeneous_coordinates() {
        let point = [2.0, -3.0, 4.0, 1.0];
        assert_eq!(Mat4::IDENTITY.transform_homogeneous(point), point);
    }

    #[test]
    fn matrix_multiplication_applies_right_hand_operand_first() {
        let scale = Mat4::from_column_major([
            2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]);
        let translation = Mat4::from_column_major([
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 3.0, 0.0, 0.0, 1.0,
        ]);
        let result = scale
            .multiply(translation)
            .transform_homogeneous([1.0, 0.0, 0.0, 1.0]);
        assert_eq!(result, [8.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn orthographic_xy_bounds_map_to_clip_edges() {
        let matrix = projection(ClipDepthRange::ZeroToOne).matrix();
        assert_eq!(
            matrix.transform_homogeneous([-2.0, -1.0, -1.0, 1.0]),
            [-1.0, -1.0, 0.0, 1.0]
        );
        assert_eq!(
            matrix.transform_homogeneous([2.0, 1.0, -11.0, 1.0]),
            [1.0, 1.0, 1.0, 1.0]
        );
    }

    #[test]
    fn orthographic_projection_supports_both_clip_depth_ranges() {
        let zero_to_one = projection(ClipDepthRange::ZeroToOne).matrix();
        let negative_to_one = projection(ClipDepthRange::NegativeOneToOne).matrix();
        assert_eq!(
            zero_to_one.transform_homogeneous([0.0, 0.0, -1.0, 1.0])[2],
            0.0
        );
        assert_eq!(
            negative_to_one.transform_homogeneous([0.0, 0.0, -1.0, 1.0])[2],
            -1.0
        );
        let far_depth = negative_to_one.transform_homogeneous([0.0, 0.0, -11.0, 1.0])[2];
        assert!((far_depth - 1.0).abs() < f64::EPSILON * 2.0);
    }

    #[test]
    fn rejects_non_finite_and_degenerate_projection_parameters() {
        assert_eq!(
            OrthographicProjection::new(
                f64::NAN,
                1.0,
                -1.0,
                1.0,
                0.0,
                10.0,
                ClipDepthRange::ZeroToOne
            ),
            Err(ProjectionError::NonFiniteParameter)
        );
        assert_eq!(
            OrthographicProjection::new(1.0, 1.0, -1.0, 1.0, 0.0, 10.0, ClipDepthRange::ZeroToOne),
            Err(ProjectionError::InvalidHorizontalBounds)
        );
        assert_eq!(
            OrthographicProjection::new(-1.0, 1.0, 2.0, 2.0, 0.0, 10.0, ClipDepthRange::ZeroToOne),
            Err(ProjectionError::InvalidVerticalBounds)
        );
        assert_eq!(
            OrthographicProjection::new(
                -1.0,
                1.0,
                -1.0,
                1.0,
                10.0,
                10.0,
                ClipDepthRange::ZeroToOne
            ),
            Err(ProjectionError::InvalidDepthRange)
        );
    }
    #[test]
    fn orthographic_projection_rejects_matrix_overflow() {
        assert_eq!(
            OrthographicProjection::new(
                0.0,
                f64::from_bits(1),
                -1.0,
                1.0,
                1.0,
                10.0,
                ClipDepthRange::ZeroToOne,
            ),
            Err(ProjectionError::NumericalOverflow)
        );
    }

    #[test]
    fn perspective_projection_maps_near_and_far_depth_boundaries() {
        for (range, near_expected, far_expected) in [
            (ClipDepthRange::ZeroToOne, 0.0, 1.0),
            (ClipDepthRange::NegativeOneToOne, -1.0, 1.0),
        ] {
            let projection =
                PerspectiveProjection::new(std::f64::consts::FRAC_PI_2, 1.0, 1.0, 11.0, range);
            let matrix = match projection {
                Ok(value) => value.matrix(),
                Err(error) => panic!("test perspective projection should be valid: {error}"),
            };
            let near = matrix.transform_homogeneous([0.0, 0.0, -1.0, 1.0]);
            let far = matrix.transform_homogeneous([0.0, 0.0, -11.0, 1.0]);
            assert!((near[2] / near[3] - near_expected).abs() < 1.0e-12);
            assert!((far[2] / far[3] - far_expected).abs() < 1.0e-12);
        }
    }

    #[test]
    fn perspective_projection_applies_aspect_ratio_and_field_of_view() {
        let projection = match PerspectiveProjection::new(
            std::f64::consts::FRAC_PI_2,
            2.0,
            1.0,
            10.0,
            ClipDepthRange::ZeroToOne,
        ) {
            Ok(value) => value.matrix(),
            Err(error) => panic!("test perspective projection should be valid: {error}"),
        };
        let horizontal = projection.transform_homogeneous([2.0, 0.0, -1.0, 1.0]);
        let vertical = projection.transform_homogeneous([0.0, 1.0, -1.0, 1.0]);
        assert!((horizontal[0] / horizontal[3] - 1.0).abs() < 1.0e-12);
        assert!((vertical[1] / vertical[3] - 1.0).abs() < 1.0e-12);
    }

    #[test]
    fn perspective_projection_rejects_invalid_parameters() {
        assert_eq!(
            PerspectiveProjection::new(0.0, 1.0, 1.0, 10.0, ClipDepthRange::ZeroToOne),
            Err(ProjectionError::InvalidFieldOfView)
        );
        assert_eq!(
            PerspectiveProjection::new(
                std::f64::consts::PI,
                1.0,
                1.0,
                10.0,
                ClipDepthRange::ZeroToOne
            ),
            Err(ProjectionError::InvalidFieldOfView)
        );
        assert_eq!(
            PerspectiveProjection::new(1.0, 0.0, 1.0, 10.0, ClipDepthRange::ZeroToOne),
            Err(ProjectionError::InvalidAspectRatio)
        );
        assert_eq!(
            PerspectiveProjection::new(1.0, 1.0, 0.0, 10.0, ClipDepthRange::ZeroToOne),
            Err(ProjectionError::InvalidDepthRange)
        );
        assert_eq!(
            PerspectiveProjection::new(1.0, 1.0, 10.0, 10.0, ClipDepthRange::ZeroToOne),
            Err(ProjectionError::InvalidDepthRange)
        );
    }
}

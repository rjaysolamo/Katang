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
}

impl std::fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::NonFiniteParameter => "projection parameters must be finite",
            Self::InvalidHorizontalBounds => "right must be greater than left",
            Self::InvalidVerticalBounds => "top must be greater than bottom",
            Self::InvalidDepthRange => "near must be positive and far must be greater than near",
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

        Ok(Self {
            left,
            right,
            bottom,
            top,
            near,
            far,
            depth_range,
        })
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

#[cfg(test)]
mod tests {
    use super::{ClipDepthRange, Mat4, OrthographicProjection, ProjectionError};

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
}

#![forbid(unsafe_code)]
//! Bounded, deterministic position constraints for coordinated motion.

use std::collections::BTreeSet;

use crate::Vec3;

/// Maximum number of positions held by one constraint graph.
pub const MAX_POSITIONS: usize = 1_024;
/// Maximum number of constraints evaluated by one constraint graph.
pub const MAX_CONSTRAINTS: usize = 256;

/// A graph-local position handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PositionId(usize);

/// Errors returned by position-constraint operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintError {
    /// A position handle does not identify a position in this graph.
    InvalidPosition,
    /// A position contains a non-finite component.
    NonFinitePosition,
    /// A position already has a constraint writing to it.
    DuplicateWriter,
    /// The dependency graph contains a cycle.
    Cycle,
    /// The graph reached a documented capacity limit.
    CapacityExceeded,
    /// A fixed distance is negative or non-finite.
    InvalidDistance,
    /// A fixed-distance target has no defined direction from its anchor.
    DegenerateDirection,
    /// Constraint evaluation produced a non-finite position.
    NonFiniteResult,
}

/// A deterministic graph of same-coordinate-space position alignments.
///
/// Each constraint writes one target position from its source or anchor.
/// All positions use the graph's shared coordinate space; fixed distances use
/// Euclidean units in that space. Constraints are evaluated in dependency
/// order, with insertion order as the stable tie-break among otherwise-ready
/// constraints. A solve is atomic: any cycle or evaluation error leaves every
/// stored position unchanged.
#[derive(Debug, Clone, Default)]
pub struct ConstraintGraph {
    positions: Vec<Vec3>,
    constraints: Vec<PositionConstraint>,
    writers: Vec<Option<usize>>,
}

#[derive(Debug, Clone, Copy)]
enum PositionConstraint {
    Alignment {
        source: PositionId,
        target: PositionId,
    },
    FixedDistance {
        anchor: PositionId,
        target: PositionId,
        distance: f64,
    },
}

impl PositionConstraint {
    fn target(self) -> PositionId {
        match self {
            Self::Alignment { target, .. } | Self::FixedDistance { target, .. } => target,
        }
    }

    fn dependency(self) -> PositionId {
        match self {
            Self::Alignment { source, .. } => source,
            Self::FixedDistance { anchor, .. } => anchor,
        }
    }
}

impl ConstraintGraph {
    /// Creates an empty constraint graph.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of positions in the graph.
    #[must_use]
    pub fn position_count(&self) -> usize {
        self.positions.len()
    }

    /// Returns the number of constraints in the graph.
    #[must_use]
    pub fn constraint_count(&self) -> usize {
        self.constraints.len()
    }

    /// Adds a position in the graph's shared coordinate space.
    pub fn add_position(&mut self, position: Vec3) -> Result<PositionId, ConstraintError> {
        validate_position(position)?;
        if self.positions.len() >= MAX_POSITIONS {
            return Err(ConstraintError::CapacityExceeded);
        }

        let id = PositionId(self.positions.len());
        self.positions.push(position);
        self.writers.push(None);
        Ok(id)
    }

    /// Returns the current value of a position.
    pub fn position(&self, id: PositionId) -> Result<Vec3, ConstraintError> {
        self.positions
            .get(id.0)
            .copied()
            .ok_or(ConstraintError::InvalidPosition)
    }

    /// Replaces a position's current value.
    pub fn set_position(&mut self, id: PositionId, position: Vec3) -> Result<(), ConstraintError> {
        validate_position(position)?;
        let value = self
            .positions
            .get_mut(id.0)
            .ok_or(ConstraintError::InvalidPosition)?;
        *value = position;
        Ok(())
    }

    /// Adds a constraint that makes target equal source.
    ///
    /// Both positions must use the same coordinate space. Each target may
    /// have only one writer. Constraints can be added in any order; evaluation
    /// resolves producer dependencies when solve is called.
    pub fn align(&mut self, source: PositionId, target: PositionId) -> Result<(), ConstraintError> {
        if source.0 >= self.positions.len() || target.0 >= self.positions.len() {
            return Err(ConstraintError::InvalidPosition);
        }
        if source == target {
            return Err(ConstraintError::Cycle);
        }
        if self.writers[target.0].is_some() {
            return Err(ConstraintError::DuplicateWriter);
        }
        if self.constraints.len() >= MAX_CONSTRAINTS {
            return Err(ConstraintError::CapacityExceeded);
        }

        let constraint_index = self.constraints.len();
        self.constraints
            .push(PositionConstraint::Alignment { source, target });
        self.writers[target.0] = Some(constraint_index);
        Ok(())
    }

    /// Adds a constraint that places `target` at a fixed distance from `anchor`.
    ///
    /// The direction is sampled from the target's current position away from
    /// the anchor when the constraint is evaluated, after its dependencies.
    /// Distance is Euclidean in the graph's shared coordinate space. A
    /// coincident pair is rejected because it has no defined direction. The
    /// distance must be finite and non-negative.
    pub fn set_distance(
        &mut self,
        anchor: PositionId,
        target: PositionId,
        distance: f64,
    ) -> Result<(), ConstraintError> {
        if anchor.0 >= self.positions.len() || target.0 >= self.positions.len() {
            return Err(ConstraintError::InvalidPosition);
        }
        if anchor == target {
            return Err(ConstraintError::DegenerateDirection);
        }
        if !distance.is_finite() || distance < 0.0 {
            return Err(ConstraintError::InvalidDistance);
        }
        if self.writers[target.0].is_some() {
            return Err(ConstraintError::DuplicateWriter);
        }
        if self.constraints.len() >= MAX_CONSTRAINTS {
            return Err(ConstraintError::CapacityExceeded);
        }
        let constraint_index = self.constraints.len();
        self.constraints.push(PositionConstraint::FixedDistance {
            anchor,
            target,
            distance,
        });
        self.writers[target.0] = Some(constraint_index);
        Ok(())
    }

    /// Evaluates every constraint once in deterministic dependency order.
    ///
    /// The operation does not mutate positions if a dependency cycle exists.
    pub fn solve(&mut self) -> Result<(), ConstraintError> {
        let count = self.constraints.len();
        let mut indegree = vec![0_usize; count];
        let mut successors = vec![Vec::new(); count];

        for (index, constraint) in self.constraints.iter().enumerate() {
            if let Some(producer) = self.writers[constraint.dependency().0] {
                indegree[index] += 1;
                successors[producer].push(index);
            }
        }

        let mut ready = BTreeSet::new();
        for (index, degree) in indegree.iter().enumerate() {
            if *degree == 0 {
                ready.insert(index);
            }
        }

        let mut order = Vec::with_capacity(count);
        while let Some(index) = ready.pop_first() {
            order.push(index);
            for successor in &successors[index] {
                indegree[*successor] -= 1;
                if indegree[*successor] == 0 {
                    ready.insert(*successor);
                }
            }
        }

        if order.len() != count {
            return Err(ConstraintError::Cycle);
        }

        let mut next_positions = self.positions.clone();
        for index in order {
            let constraint = self.constraints[index];
            let target = constraint.target();
            let position = match constraint {
                PositionConstraint::Alignment { source, .. } => next_positions[source.0],
                PositionConstraint::FixedDistance {
                    anchor, distance, ..
                } => fixed_distance_position(
                    next_positions[anchor.0],
                    next_positions[target.0],
                    distance,
                )?,
            };
            next_positions[target.0] = position;
        }
        self.positions = next_positions;
        Ok(())
    }
}

fn fixed_distance_position(
    anchor: Vec3,
    target: Vec3,
    distance: f64,
) -> Result<Vec3, ConstraintError> {
    if distance == 0.0 {
        return Ok(anchor);
    }

    let mut delta = Vec3::new(
        target.x - anchor.x,
        target.y - anchor.y,
        target.z - anchor.z,
    );
    if !delta.x.is_finite() || !delta.y.is_finite() || !delta.z.is_finite() {
        // Halving both endpoints preserves direction while preventing an
        // otherwise representable direction from overflowing during subtraction.
        delta = Vec3::new(
            target.x * 0.5 - anchor.x * 0.5,
            target.y * 0.5 - anchor.y * 0.5,
            target.z * 0.5 - anchor.z * 0.5,
        );
    }

    let scale = delta.x.abs().max(delta.y.abs()).max(delta.z.abs());
    if scale == 0.0 {
        return Err(ConstraintError::DegenerateDirection);
    }
    if !scale.is_finite() {
        return Err(ConstraintError::NonFiniteResult);
    }

    // Normalize after scaling by the largest component. This avoids both
    // underflow for subnormal directions and overflow in the vector length.
    let scaled = Vec3::new(delta.x / scale, delta.y / scale, delta.z / scale);
    let length = scaled.x.hypot(scaled.y).hypot(scaled.z);
    if !length.is_finite() || length == 0.0 {
        return Err(ConstraintError::NonFiniteResult);
    }
    let direction = Vec3::new(
        scaled.x / length,
        scaled.y / length,
        scaled.z / length,
    );

    let position = Vec3::new(
        anchor.x + direction.x * distance,
        anchor.y + direction.y * distance,
        anchor.z + direction.z * distance,
    );
    validate_position(position).map_err(|_| ConstraintError::NonFiniteResult)?;
    Ok(position)
}

fn validate_position(position: Vec3) -> Result<(), ConstraintError> {
    if position.x.is_finite() && position.y.is_finite() && position.z.is_finite() {
        Ok(())
    } else {
        Err(ConstraintError::NonFinitePosition)
    }
}

#[cfg(test)]
mod tests {
    use super::{ConstraintError, ConstraintGraph, MAX_CONSTRAINTS, MAX_POSITIONS};
    use crate::Vec3;

    #[test]
    fn resolves_chained_constraints_independent_of_insertion_order() {
        let mut graph = ConstraintGraph::new();
        let source = graph
            .add_position(Vec3::new(1.0, 2.0, 3.0))
            .expect("position");
        let middle = graph.add_position(Vec3::default()).expect("position");
        let target = graph.add_position(Vec3::default()).expect("position");

        graph.align(middle, target).expect("alignment");
        graph.align(source, middle).expect("alignment");
        graph.solve().expect("acyclic graph");

        assert_eq!(graph.position(middle), Ok(Vec3::new(1.0, 2.0, 3.0)));
        assert_eq!(graph.position(target), Ok(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn preserves_insertion_order_for_independent_constraints() {
        let mut graph = ConstraintGraph::new();
        let first_source = graph
            .add_position(Vec3::new(1.0, 0.0, 0.0))
            .expect("position");
        let first_target = graph.add_position(Vec3::default()).expect("position");
        let second_source = graph
            .add_position(Vec3::new(2.0, 0.0, 0.0))
            .expect("position");
        let second_target = graph.add_position(Vec3::default()).expect("position");

        graph.align(first_source, first_target).expect("alignment");
        graph
            .align(second_source, second_target)
            .expect("alignment");
        graph.solve().expect("acyclic graph");

        assert_eq!(graph.position(first_target), Ok(Vec3::new(1.0, 0.0, 0.0)));
        assert_eq!(graph.position(second_target), Ok(Vec3::new(2.0, 0.0, 0.0)));
    }

    #[test]
    fn places_target_at_fixed_distance_from_anchor() {
        let mut graph = ConstraintGraph::new();
        let anchor = graph
            .add_position(Vec3::new(1.0, 2.0, 3.0))
            .expect("position");
        let target = graph
            .add_position(Vec3::new(4.0, 2.0, 3.0))
            .expect("position");
        graph
            .set_distance(anchor, target, 5.0)
            .expect("distance constraint");
        graph.solve().expect("valid constraint");
        assert_eq!(graph.position(target), Ok(Vec3::new(6.0, 2.0, 3.0)));
    }

    #[test]
    fn zero_fixed_distance_collapses_target_without_a_direction() {
        let mut graph = ConstraintGraph::new();
        let anchor = graph
            .add_position(Vec3::new(1.0, 2.0, 3.0))
            .expect("position");
        let target = graph
            .add_position(Vec3::new(4.0, 5.0, 6.0))
            .expect("position");

        graph
            .set_distance(anchor, target, 0.0)
            .expect("zero distance");
        graph.solve().expect("zero distance needs no direction");

        assert_eq!(graph.position(target), Ok(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn rejects_invalid_fixed_distances_and_degenerate_directions() {
        let mut graph = ConstraintGraph::new();
        let anchor = graph.add_position(Vec3::default()).expect("position");
        let target = graph
            .add_position(Vec3::new(1.0, 0.0, 0.0))
            .expect("position");
        assert_eq!(
            graph.set_distance(anchor, target, f64::NAN),
            Err(ConstraintError::InvalidDistance)
        );
        assert_eq!(
            graph.set_distance(anchor, target, -1.0),
            Err(ConstraintError::InvalidDistance)
        );
        let coincident = graph.add_position(Vec3::default()).expect("position");
        graph
            .set_distance(anchor, coincident, 2.0)
            .expect("distance constraint");
        assert_eq!(graph.solve(), Err(ConstraintError::DegenerateDirection));
        assert_eq!(graph.position(coincident), Ok(Vec3::default()));
    }

    #[test]
    fn fixed_distance_constraints_follow_anchor_dependencies() {
        let mut graph = ConstraintGraph::new();
        let source = graph
            .add_position(Vec3::new(2.0, 0.0, 0.0))
            .expect("position");
        let anchor = graph.add_position(Vec3::default()).expect("position");
        let target = graph
            .add_position(Vec3::new(2.0, 3.0, 0.0))
            .expect("position");
        graph
            .set_distance(anchor, target, 4.0)
            .expect("distance constraint");
        graph.align(source, anchor).expect("alignment");
        graph.solve().expect("acyclic graph");
        assert_eq!(graph.position(anchor), Ok(Vec3::new(2.0, 0.0, 0.0)));
        assert_eq!(graph.position(target), Ok(Vec3::new(2.0, 4.0, 0.0)));
    }

    #[test]
    fn repeated_solves_are_deterministic_and_idempotent() {
        let mut graph = ConstraintGraph::new();
        let anchor = graph
            .add_position(Vec3::new(1.0, 2.0, 3.0))
            .expect("position");
        let target = graph
            .add_position(Vec3::new(4.0, 2.0, 3.0))
            .expect("position");
        graph
            .set_distance(anchor, target, 5.0)
            .expect("distance constraint");

        graph.solve().expect("first solve");
        let first_result = graph.position(target);
        graph.solve().expect("second solve");

        assert_eq!(first_result, Ok(Vec3::new(6.0, 2.0, 3.0)));
        assert_eq!(graph.position(target), first_result);
    }

    #[test]
    fn evaluation_failure_does_not_commit_partial_positions() {
        let mut graph = ConstraintGraph::new();
        let source = graph
            .add_position(Vec3::new(3.0, 0.0, 0.0))
            .expect("position");
        let aligned = graph.add_position(Vec3::default()).expect("position");
        let anchor = graph
            .add_position(Vec3::new(f64::MAX * 0.75, 0.0, 0.0))
            .expect("position");
        let target = graph
            .add_position(Vec3::new(f64::MAX, 0.0, 0.0))
            .expect("position");

        graph.align(source, aligned).expect("alignment");
        graph
            .set_distance(anchor, target, f64::MAX)
            .expect("distance constraint");

        assert_eq!(graph.solve(), Err(ConstraintError::NonFiniteResult));
        assert_eq!(graph.position(aligned), Ok(Vec3::default()));
        assert_eq!(graph.position(target), Ok(Vec3::new(f64::MAX, 0.0, 0.0)));
    }

    #[test]
    fn fixed_distance_accepts_nonzero_subnormal_directions() {
        let mut graph = ConstraintGraph::new();
        let anchor = graph.add_position(Vec3::default()).expect("position");
        let target = graph
            .add_position(Vec3::new(f64::from_bits(1), 0.0, 0.0))
            .expect("position");

        graph
            .set_distance(anchor, target, 2.0)
            .expect("distance constraint");
        graph.solve().expect("nonzero direction");

        assert_eq!(graph.position(target), Ok(Vec3::new(2.0, 0.0, 0.0)));
    }

    #[test]
    fn fixed_distance_normalizes_vectors_whose_length_exceeds_f64_max() {
        let mut graph = ConstraintGraph::new();
        let anchor = graph.add_position(Vec3::default()).expect("position");
        let target = graph
            .add_position(Vec3::new(f64::MAX, f64::MAX, 0.0))
            .expect("position");

        graph
            .set_distance(anchor, target, 10.0)
            .expect("distance constraint");
        graph.solve().expect("finite normalized direction");

        let position = graph.position(target).expect("target");
        let expected = 10.0 / std::f64::consts::SQRT_2;
        assert!((position.x - expected).abs() < 1.0e-12);
        assert!((position.y - expected).abs() < 1.0e-12);
        assert_eq!(position.z, 0.0);
    }

    #[test]
    fn fixed_distance_handles_endpoint_subtraction_overflow() {
        let mut graph = ConstraintGraph::new();
        let anchor = graph
            .add_position(Vec3::new(-f64::MAX, 0.0, 0.0))
            .expect("position");
        let target = graph
            .add_position(Vec3::new(f64::MAX, f64::MAX, 0.0))
            .expect("position");

        graph
            .set_distance(anchor, target, 1.0)
            .expect("distance constraint");
        graph.solve().expect("scaled endpoint difference");

        let position = graph.position(target).expect("target");
        assert_eq!(position.x, -f64::MAX);
        assert!((position.y - (1.0 / 5.0_f64.sqrt())).abs() < 1.0e-12);
        assert_eq!(position.z, 0.0);
    }

    #[test]
    fn rejects_duplicate_writers() {
        let mut graph = ConstraintGraph::new();
        let first = graph.add_position(Vec3::default()).expect("position");
        let second = graph.add_position(Vec3::default()).expect("position");
        let target = graph.add_position(Vec3::default()).expect("position");

        graph.align(first, target).expect("first writer");
        assert_eq!(
            graph.align(second, target),
            Err(ConstraintError::DuplicateWriter)
        );
    }

    #[test]
    fn detects_cycles_without_mutating_positions() {
        let mut graph = ConstraintGraph::new();
        let first = graph
            .add_position(Vec3::new(1.0, 0.0, 0.0))
            .expect("position");
        let second = graph
            .add_position(Vec3::new(2.0, 0.0, 0.0))
            .expect("position");

        graph.align(first, second).expect("first alignment");
        graph.align(second, first).expect("second alignment");

        assert_eq!(graph.solve(), Err(ConstraintError::Cycle));
        assert_eq!(graph.position(first), Ok(Vec3::new(1.0, 0.0, 0.0)));
        assert_eq!(graph.position(second), Ok(Vec3::new(2.0, 0.0, 0.0)));
    }

    #[test]
    fn rejects_invalid_handles_and_non_finite_positions() {
        let mut graph = ConstraintGraph::new();
        let source = graph.add_position(Vec3::default()).expect("position");

        assert_eq!(
            graph.add_position(Vec3::new(f64::NAN, 0.0, 0.0)),
            Err(ConstraintError::NonFinitePosition)
        );
        assert_eq!(
            graph.set_position(source, Vec3::new(0.0, f64::INFINITY, 0.0)),
            Err(ConstraintError::NonFinitePosition)
        );
        assert_eq!(
            graph.position(super::PositionId(1)),
            Err(ConstraintError::InvalidPosition)
        );
    }

    #[test]
    fn enforces_position_and_constraint_limits() {
        let mut positions = ConstraintGraph::new();
        for _ in 0..MAX_POSITIONS {
            positions
                .add_position(Vec3::default())
                .expect("within limit");
        }
        assert_eq!(
            positions.add_position(Vec3::default()),
            Err(ConstraintError::CapacityExceeded)
        );

        let mut constraints = ConstraintGraph::new();
        for _ in 0..MAX_CONSTRAINTS {
            let source = constraints.add_position(Vec3::default()).expect("position");
            let target = constraints.add_position(Vec3::default()).expect("position");
            constraints.align(source, target).expect("within limit");
        }
        let source = constraints.add_position(Vec3::default()).expect("position");
        let target = constraints.add_position(Vec3::default()).expect("position");
        assert_eq!(
            constraints.align(source, target),
            Err(ConstraintError::CapacityExceeded)
        );
    }
}

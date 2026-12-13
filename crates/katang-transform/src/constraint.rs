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
}

/// A deterministic graph of same-coordinate-space position alignments.
///
/// Each constraint copies one source position into one target position.
/// Constraints are evaluated in dependency order, with insertion order as
/// the stable tie-break among otherwise-ready constraints. A solve is atomic:
/// cycles are detected before any graph positions are changed.
#[derive(Debug, Clone, Default)]
pub struct ConstraintGraph {
    positions: Vec<Vec3>,
    constraints: Vec<Alignment>,
    writers: Vec<Option<usize>>,
}

#[derive(Debug, Clone, Copy)]
struct Alignment {
    source: PositionId,
    target: PositionId,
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
        self.constraints.push(Alignment { source, target });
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
            if let Some(producer) = self.writers[constraint.source.0] {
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
            next_positions[constraint.target.0] = next_positions[constraint.source.0];
        }
        self.positions = next_positions;
        Ok(())
    }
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

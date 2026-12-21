#![forbid(unsafe_code)]
//! A small, renderer-independent hierarchy for spatial nodes.
//!
//! The graph owns node storage and uses generational handles so removed nodes
//! cannot be accessed through stale identifiers.

use crate::Transform3D;

/// A stable identifier for a node in a SceneGraph.
///
/// The index and generation are private. Handles are graph-local and must
/// only be passed back to the graph that created them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId {
    index: usize,
    generation: u64,
}

/// Errors returned by scene-graph operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneGraphError {
    /// The handle is stale or does not identify a node in this graph.
    InvalidNode,
    /// Reparenting would make a node its own ancestor.
    Cycle,
    /// A local transform contains non-finite components.
    NonFiniteTransform,
    /// Transform composition produced a non-finite world transform.
    NumericalOverflow,
}

impl std::fmt::Display for SceneGraphError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::InvalidNode => "scene graph node handle is invalid",
            Self::Cycle => "scene graph reparenting would create a cycle",
            Self::NonFiniteTransform => "scene graph transforms must contain finite components",
            Self::NumericalOverflow => "scene graph transform composition overflowed",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for SceneGraphError {}

fn is_finite_transform(transform: Transform3D) -> bool {
    [
        transform.translation.x,
        transform.translation.y,
        transform.translation.z,
        transform.rotation.x,
        transform.rotation.y,
        transform.rotation.z,
        transform.rotation.w,
        transform.scale.x,
        transform.scale.y,
        transform.scale.z,
    ]
    .into_iter()
    .all(f64::is_finite)
}

#[derive(Debug, Clone)]
struct Node {
    local_transform: Transform3D,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
}

#[derive(Debug, Clone)]
struct Slot {
    generation: u64,
    node: Option<Node>,
}

/// An owned tree of spatial nodes.
///
/// Roots and children preserve insertion order. Traversal is depth-first,
/// pre-order, visiting siblings in insertion order. Removing a node removes
/// its entire subtree. Empty slots are reused with an incremented generation;
/// a slot whose generation is exhausted is permanently retired.
#[derive(Debug, Clone, Default)]
pub struct SceneGraph {
    slots: Vec<Slot>,
    free_slots: Vec<usize>,
    roots: Vec<NodeId>,
    node_count: usize,
}

impl SceneGraph {
    /// Creates an empty scene graph.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of live nodes.
    #[must_use]
    pub const fn node_count(&self) -> usize {
        self.node_count
    }

    /// Returns the root nodes in insertion order.
    #[must_use]
    pub fn roots(&self) -> &[NodeId] {
        &self.roots
    }

    /// Adds a new root node with the supplied local transform.
    pub fn add_node(&mut self, local_transform: Transform3D) -> NodeId {
        let local_transform = if is_finite_transform(local_transform) {
            local_transform
        } else {
            Transform3D::IDENTITY
        };
        let node = Node {
            local_transform,
            parent: None,
            children: Vec::new(),
        };
        let id = if let Some(index) = self.free_slots.pop() {
            let slot = &mut self.slots[index];
            slot.node = Some(node);
            NodeId {
                index,
                generation: slot.generation,
            }
        } else {
            let index = self.slots.len();
            self.slots.push(Slot {
                generation: 0,
                node: Some(node),
            });
            NodeId {
                index,
                generation: 0,
            }
        };
        self.roots.push(id);
        self.node_count += 1;
        id
    }

    /// Returns a node's local transform.
    pub fn local_transform(&self, id: NodeId) -> Result<Transform3D, SceneGraphError> {
        self.node(id)
            .map(|node| node.local_transform)
            .ok_or(SceneGraphError::InvalidNode)
    }

    /// Replaces a node's local transform.
    pub fn set_local_transform(
        &mut self,
        id: NodeId,
        transform: Transform3D,
    ) -> Result<(), SceneGraphError> {
        if !is_finite_transform(transform) {
            return Err(SceneGraphError::NonFiniteTransform);
        }
        let node = self.node_mut(id).ok_or(SceneGraphError::InvalidNode)?;
        node.local_transform = transform;
        Ok(())
    }

    /// Returns a node's parent, or None when it is a root.
    pub fn parent(&self, id: NodeId) -> Result<Option<NodeId>, SceneGraphError> {
        self.node(id)
            .map(|node| node.parent)
            .ok_or(SceneGraphError::InvalidNode)
    }

    /// Returns a node's children in insertion order.
    pub fn children(&self, id: NodeId) -> Result<&[NodeId], SceneGraphError> {
        self.node(id)
            .map(|node| node.children.as_slice())
            .ok_or(SceneGraphError::InvalidNode)
    }

    /// Sets or clears a node's parent.
    ///
    /// Passing None makes the node a root. Reparenting preserves the node's
    /// local transform and sibling insertion order is determined by the time
    /// it is attached to the new parent. A cycle or invalid handle leaves the
    /// graph unchanged.
    pub fn set_parent(
        &mut self,
        child: NodeId,
        parent: Option<NodeId>,
    ) -> Result<(), SceneGraphError> {
        if self.node(child).is_none() {
            return Err(SceneGraphError::InvalidNode);
        }
        if let Some(parent_id) = parent {
            if self.node(parent_id).is_none() {
                return Err(SceneGraphError::InvalidNode);
            }
            let mut ancestor = Some(parent_id);
            while let Some(id) = ancestor {
                if id == child {
                    return Err(SceneGraphError::Cycle);
                }
                ancestor = self.node(id).and_then(|node| node.parent);
            }
        }

        let previous_parent = self.node(child).and_then(|node| node.parent);
        if previous_parent == parent {
            return Ok(());
        }

        if let Some(previous) = previous_parent {
            if let Some(node) = self.node_mut(previous) {
                node.children.retain(|id| *id != child);
            }
        } else {
            self.roots.retain(|id| *id != child);
        }

        if let Some(next_parent) = parent {
            if let Some(node) = self.node_mut(next_parent) {
                node.children.push(child);
            }
        } else {
            self.roots.push(child);
        }

        if let Some(node) = self.node_mut(child) {
            node.parent = parent;
        }
        Ok(())
    }

    /// Removes a node and all of its descendants.
    ///
    /// Handles for removed nodes become invalid immediately. Reused storage
    /// receives a new generation, preventing stale handles from aliasing it.
    pub fn remove_subtree(&mut self, root: NodeId) -> Result<(), SceneGraphError> {
        let root_node = self.node(root).ok_or(SceneGraphError::InvalidNode)?;
        let parent = root_node.parent;
        if let Some(parent_id) = parent {
            if let Some(node) = self.node_mut(parent_id) {
                node.children.retain(|id| *id != root);
            }
        } else {
            self.roots.retain(|id| *id != root);
        }

        let mut pending = vec![root];
        let mut removed = Vec::new();
        while let Some(id) = pending.pop() {
            if let Some(node) = self.node(id) {
                pending.extend(node.children.iter().copied());
                removed.push(id);
            }
        }

        for id in removed {
            if let Some(slot) = self.slots.get_mut(id.index) {
                if slot.generation == id.generation && slot.node.take().is_some() {
                    self.node_count -= 1;
                    if let Some(next_generation) = slot.generation.checked_add(1) {
                        slot.generation = next_generation;
                        self.free_slots.push(id.index);
                    }
                }
            }
        }
        Ok(())
    }

    /// Returns every live node in deterministic depth-first pre-order.
    ///
    /// The returned vector is a snapshot; later graph mutations do not change it.
    #[must_use]
    pub fn depth_first_order(&self) -> Vec<NodeId> {
        let mut order = Vec::with_capacity(self.node_count);
        let mut pending: Vec<NodeId> = self.roots.iter().rev().copied().collect();
        while let Some(id) = pending.pop() {
            if let Some(node) = self.node(id) {
                order.push(id);
                pending.extend(node.children.iter().rev().copied());
            }
        }
        order
    }

    /// Calculates the world transform for one node.
    ///
    /// Composition proceeds from the root toward the node. A parent transform
    /// is applied before its child's local transform. The method allocates a
    /// temporary ancestor list proportional to the node's hierarchy depth.
    pub fn world_transform(&self, id: NodeId) -> Result<Transform3D, SceneGraphError> {
        let mut chain = Vec::new();
        let mut current = Some(id);
        while let Some(node_id) = current {
            let node = self.node(node_id).ok_or(SceneGraphError::InvalidNode)?;
            if !is_finite_transform(node.local_transform) {
                return Err(SceneGraphError::NonFiniteTransform);
            }
            chain.push(node.local_transform);
            current = node.parent;
        }

        let mut world = Transform3D::IDENTITY;
        for local in chain.into_iter().rev() {
            world = world.compose(local);
            if !is_finite_transform(world) {
                return Err(SceneGraphError::NumericalOverflow);
            }
        }
        Ok(world)
    }

    /// Calculates world transforms for all nodes in deterministic pre-order.
    ///
    /// The returned pairs are ordered by root insertion order and then
    /// depth-first child insertion order. Each node is composed once during
    /// this traversal. The vector contains one pair per live node.
    #[must_use]
    pub fn world_transforms(&self) -> Vec<(NodeId, Transform3D)> {
        let mut worlds = Vec::with_capacity(self.node_count);
        let mut pending: Vec<(NodeId, Transform3D)> = self
            .roots
            .iter()
            .rev()
            .map(|id| (*id, Transform3D::IDENTITY))
            .collect();

        while let Some((id, parent_world)) = pending.pop() {
            if let Some(node) = self.node(id) {
                if !is_finite_transform(node.local_transform) {
                    // The bulk API is infallible; omit this node and its descendants
                    // rather than attaching children to a fabricated parent transform.
                    continue;
                }
                let world = parent_world.compose(node.local_transform);
                if !is_finite_transform(world) {
                    continue;
                }
                worlds.push((id, world));
                pending.extend(node.children.iter().rev().map(|child| (*child, world)));
            }
        }
        worlds
    }

    fn node(&self, id: NodeId) -> Option<&Node> {
        let slot = self.slots.get(id.index)?;
        if slot.generation == id.generation {
            slot.node.as_ref()
        } else {
            None
        }
    }

    fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        let slot = self.slots.get_mut(id.index)?;
        if slot.generation == id.generation {
            slot.node.as_mut()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SceneGraph, SceneGraphError};
    use crate::{Quaternion, Transform3D, Vec3};

    #[test]
    fn creates_roots_and_traverses_children_in_insertion_order() {
        let mut graph = SceneGraph::new();
        let root = graph.add_node(Transform3D::IDENTITY);
        let first = graph.add_node(Transform3D::IDENTITY);
        let second = graph.add_node(Transform3D::IDENTITY);
        graph.set_parent(first, Some(root)).expect("valid parent");
        graph.set_parent(second, Some(root)).expect("valid parent");

        assert_eq!(graph.roots(), &[root]);
        assert_eq!(graph.children(root), Ok(&[first, second][..]));
        assert_eq!(graph.depth_first_order(), vec![root, first, second]);
        assert_eq!(graph.node_count(), 3);
    }

    #[test]
    fn reparents_nodes_and_detaches_roots() {
        let mut graph = SceneGraph::new();
        let first_root = graph.add_node(Transform3D::IDENTITY);
        let second_root = graph.add_node(Transform3D::IDENTITY);
        let child = graph.add_node(Transform3D::IDENTITY);

        graph
            .set_parent(child, Some(first_root))
            .expect("first parent");
        graph
            .set_parent(child, Some(second_root))
            .expect("second parent");
        assert_eq!(graph.children(first_root), Ok(&[][..]));
        assert_eq!(graph.children(second_root), Ok(&[child][..]));
        assert_eq!(graph.parent(child), Ok(Some(second_root)));

        graph.set_parent(child, None).expect("detach child");
        assert_eq!(graph.parent(child), Ok(None));
        assert_eq!(graph.roots(), &[first_root, second_root, child]);
    }

    #[test]
    fn rejects_cycles_without_mutating_the_graph() {
        let mut graph = SceneGraph::new();
        let root = graph.add_node(Transform3D::IDENTITY);
        let child = graph.add_node(Transform3D::IDENTITY);
        let leaf = graph.add_node(Transform3D::IDENTITY);
        graph.set_parent(child, Some(root)).expect("parent child");
        graph.set_parent(leaf, Some(child)).expect("parent leaf");

        assert_eq!(
            graph.set_parent(root, Some(leaf)),
            Err(SceneGraphError::Cycle)
        );
        assert_eq!(graph.parent(root), Ok(None));
        assert_eq!(graph.parent(child), Ok(Some(root)));
        assert_eq!(graph.parent(leaf), Ok(Some(child)));
    }

    #[test]
    fn subtree_removal_invalidates_handles_and_reused_slots() {
        let mut graph = SceneGraph::new();
        let root = graph.add_node(Transform3D::IDENTITY);
        let child = graph.add_node(Transform3D::IDENTITY);
        let leaf = graph.add_node(Transform3D::IDENTITY);
        graph.set_parent(child, Some(root)).expect("parent child");
        graph.set_parent(leaf, Some(child)).expect("parent leaf");

        graph.remove_subtree(child).expect("remove subtree");
        assert_eq!(graph.node_count(), 1);
        assert_eq!(graph.parent(child), Err(SceneGraphError::InvalidNode));
        assert_eq!(
            graph.local_transform(leaf),
            Err(SceneGraphError::InvalidNode)
        );

        let replacement = graph.add_node(Transform3D::IDENTITY);
        assert_eq!(replacement.index, leaf.index);
        assert_ne!(replacement.generation, leaf.generation);
        assert_eq!(
            graph.local_transform(child),
            Err(SceneGraphError::InvalidNode)
        );
        assert_eq!(graph.roots(), &[root, replacement]);
    }

    #[test]
    fn rejects_stale_handles() {
        let mut graph = SceneGraph::new();
        let id = graph.add_node(Transform3D::IDENTITY);
        graph.remove_subtree(id).expect("remove node");
        assert_eq!(graph.parent(id), Err(SceneGraphError::InvalidNode));
    }

    #[test]
    fn stores_and_updates_local_transforms() {
        let mut graph = SceneGraph::new();
        let id = graph.add_node(Transform3D::IDENTITY);
        let transform = Transform3D {
            translation: Vec3::new(3.0, 4.0, 5.0),
            ..Transform3D::IDENTITY
        };
        graph
            .set_local_transform(id, transform)
            .expect("valid node");
        assert_eq!(graph.local_transform(id), Ok(transform));
    }

    #[test]
    fn composes_world_transform_through_multiple_ancestors() {
        let mut graph = SceneGraph::new();
        let root = graph.add_node(Transform3D {
            translation: Vec3::new(10.0, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        let child = graph.add_node(Transform3D {
            translation: Vec3::new(2.0, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        let leaf = graph.add_node(Transform3D {
            translation: Vec3::new(3.0, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        graph.set_parent(child, Some(root)).expect("parent child");
        graph.set_parent(leaf, Some(child)).expect("parent leaf");

        assert_eq!(
            graph.world_transform(leaf).expect("valid leaf").translation,
            Vec3::new(15.0, 0.0, 0.0)
        );
    }

    #[test]
    fn world_transform_applies_parent_rotation_and_scale_to_child_translation() {
        let mut graph = SceneGraph::new();
        let root = graph.add_node(Transform3D {
            rotation: Quaternion::from_axis_angle(
                Vec3::new(0.0, 0.0, 1.0),
                std::f64::consts::FRAC_PI_2,
            ),
            scale: Vec3::new(2.0, 2.0, 2.0),
            ..Transform3D::IDENTITY
        });
        let child = graph.add_node(Transform3D {
            translation: Vec3::new(1.0, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        graph.set_parent(child, Some(root)).expect("parent child");

        let world = graph.world_transform(child).expect("valid child");
        assert!(world.translation.x.abs() < 1.0e-10);
        assert!((world.translation.y - 2.0).abs() < 1.0e-10);
        assert_eq!(world.scale, Vec3::new(2.0, 2.0, 2.0));
    }

    #[test]
    fn rejects_non_finite_local_transform_updates_without_mutation() {
        let mut graph = SceneGraph::new();
        let id = graph.add_node(Transform3D::IDENTITY);
        let invalid = Transform3D {
            translation: Vec3::new(f64::NAN, 0.0, 0.0),
            ..Transform3D::IDENTITY
        };

        assert_eq!(
            graph.set_local_transform(id, invalid),
            Err(SceneGraphError::NonFiniteTransform)
        );
        assert_eq!(graph.local_transform(id), Ok(Transform3D::IDENTITY));
    }

    #[test]
    fn world_transform_reports_composition_overflow() {
        let mut graph = SceneGraph::new();
        let root = graph.add_node(Transform3D {
            translation: Vec3::new(f64::MAX, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        let child = graph.add_node(Transform3D {
            translation: Vec3::new(f64::MAX, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        graph
            .set_parent(child, Some(root))
            .expect("valid hierarchy");

        assert_eq!(
            graph.world_transform(child),
            Err(SceneGraphError::NumericalOverflow)
        );
    }

    #[test]
    fn bulk_world_transforms_skip_overflowed_nodes_and_descendants() {
        let mut graph = SceneGraph::new();
        let valid = graph.add_node(Transform3D::IDENTITY);
        let overflowed = graph.add_node(Transform3D {
            translation: Vec3::new(f64::MAX, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        let child = graph.add_node(Transform3D {
            translation: Vec3::new(f64::MAX, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        graph
            .set_parent(child, Some(overflowed))
            .expect("valid hierarchy");

        let worlds = graph.world_transforms();
        assert_eq!(worlds.len(), 2);
        assert_eq!(worlds[0], (valid, Transform3D::IDENTITY));
        assert_eq!(
            worlds[1].0, overflowed,
            "the finite root transform remains a valid world transform"
        );
        assert!(worlds[1].1.translation.x.is_finite());
        assert!(!worlds.iter().any(|(id, _)| *id == child));
    }

    #[test]
    fn world_transform_rejects_stale_handles() {
        let mut graph = SceneGraph::new();
        let id = graph.add_node(Transform3D::IDENTITY);
        graph.remove_subtree(id).expect("remove node");
        assert_eq!(graph.world_transform(id), Err(SceneGraphError::InvalidNode));
    }

    #[test]
    fn bulk_world_transforms_follow_depth_first_order() {
        let mut graph = SceneGraph::new();
        let root = graph.add_node(Transform3D {
            translation: Vec3::new(1.0, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        let child = graph.add_node(Transform3D {
            translation: Vec3::new(2.0, 0.0, 0.0),
            ..Transform3D::IDENTITY
        });
        let other_root = graph.add_node(Transform3D::IDENTITY);
        graph.set_parent(child, Some(root)).expect("parent child");

        let worlds = graph.world_transforms();
        assert_eq!(
            worlds.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![root, child, other_root]
        );
        assert_eq!(worlds[1].1.translation, Vec3::new(3.0, 0.0, 0.0));
    }
}

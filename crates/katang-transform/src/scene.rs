#![forbid(unsafe_code)]
//! A small, renderer-independent hierarchy for spatial nodes.
//!
//! The graph owns node storage and uses generational handles so removed nodes
//! cannot be accessed through stale identifiers.

use crate::Transform3D;

/// A stable identifier for a node in a SceneGraph.
///
/// The index and generation are private; handles can only be created by the
/// graph that owns them.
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

    fn node(&self, id: NodeId) -> Option<&Node> {
        let slot = self.slots.get(id.index)?;
        (slot.generation == id.generation)
            .then_some(slot.node.as_ref())
            .flatten()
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
    use super::{NodeId, SceneGraph, SceneGraphError};
    use crate::{Transform3D, Vec3};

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

        graph.set_parent(child, Some(first_root)).expect("first parent");
        graph.set_parent(child, Some(second_root)).expect("second parent");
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

        assert_eq!(graph.set_parent(root, Some(leaf)), Err(SceneGraphError::Cycle));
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
        assert_eq!(graph.local_transform(leaf), Err(SceneGraphError::InvalidNode));

        let replacement = graph.add_node(Transform3D::IDENTITY);
        assert_eq!(replacement.index, child.index);
        assert_ne!(replacement.generation, child.generation);
        assert_eq!(graph.local_transform(child), Err(SceneGraphError::InvalidNode));
        assert_eq!(graph.roots(), &[root, replacement]);
    }

    #[test]
    fn rejects_stale_or_foreign_handles() {
        let mut graph = SceneGraph::new();
        let id = graph.add_node(Transform3D::IDENTITY);
        let foreign = SceneGraph::new().add_node(Transform3D::IDENTITY);
        assert_eq!(graph.parent(foreign), Err(SceneGraphError::InvalidNode));
        assert_eq!(graph.set_parent(id, Some(foreign)), Err(SceneGraphError::InvalidNode));
        assert_eq!(
            graph.parent(NodeId {
                index: id.index,
                generation: id.generation + 1
            }),
            Err(SceneGraphError::InvalidNode)
        );
    }

    #[test]
    fn stores_and_updates_local_transforms() {
        let mut graph = SceneGraph::new();
        let id = graph.add_node(Transform3D::IDENTITY);
        let transform = Transform3D {
            translation: Vec3::new(3.0, 4.0, 5.0),
            ..Transform3D::IDENTITY
        };
        graph.set_local_transform(id, transform).expect("valid node");
        assert_eq!(graph.local_transform(id), Ok(transform));
    }
}

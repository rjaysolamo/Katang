#![forbid(unsafe_code)]
//! Named skeletal joints built on Katang's existing scene graph.
//!
//! A skeleton stores one local bind transform per joint and evaluates local
//! pose overrides through the same parent-first TRS composition used by
//! `katang-transform::scene`. It does not implement mesh skinning, inverse
//! kinematics, model import, or a second animation clock.
//!
//! The transform convention is local-to-parent translation, quaternion
//! rotation, and component scale. Composition is parent-first and does not
//! represent shear. A planar 2D rig can use the XY plane (Z translation zero,
//! rotation around Z, and unit Z scale); all values remain in engine units.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::Transform3D;
use crate::scene::{NodeId, SceneGraph, SceneGraphError};

/// Stable, skeleton-local identity for one joint.
///
/// IDs are allocated by the owning skeleton and are not interchangeable
/// between skeleton instances.
#[derive(Debug, Clone)]
pub struct JointId {
    owner: Arc<()>,
    node: NodeId,
}

impl PartialEq for JointId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner) && self.node == other.node
    }
}

impl Eq for JointId {}

impl Hash for JointId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (Arc::as_ptr(&self.owner) as usize).hash(state);
        self.node.hash(state);
    }
}

/// Errors returned by skeletal hierarchy and pose operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkeletonError {
    /// Joint names must contain at least one non-whitespace character.
    EmptyName,
    /// Joint names must be unique within a skeleton.
    DuplicateName,
    /// The supplied joint identifier does not belong to this skeleton.
    InvalidJoint,
    /// A bind or pose transform contains a non-finite component.
    NonFiniteTransform,
    /// A bind or pose transform contains a zero-length rotation quaternion.
    InvalidRotation,
    /// A graph operation rejected the requested hierarchy change.
    Graph(SceneGraphError),
}

impl std::fmt::Display for SkeletonError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyName => formatter.write_str("joint name must not be empty"),
            Self::DuplicateName => formatter.write_str("joint name already exists in skeleton"),
            Self::InvalidJoint => formatter.write_str("joint identifier is invalid"),
            Self::NonFiniteTransform => {
                formatter.write_str("joint transforms must contain finite components")
            }
            Self::InvalidRotation => {
                formatter.write_str("joint rotation quaternion must have non-zero length")
            }
            Self::Graph(error) => write!(formatter, "skeleton hierarchy error: {error}"),
        }
    }
}

impl std::error::Error for SkeletonError {}

/// A named joint hierarchy with immutable bind-pose metadata and mutable pose.
///
/// Joint names are unique and case-sensitive. Parent/child ordering and pose
/// evaluation follow deterministic depth-first pre-order. The skeleton owns
/// its hierarchy; it does not load assets or allocate renderer resources.
#[derive(Debug, Default)]
pub struct Skeleton {
    identity: Arc<()>,
    graph: SceneGraph,
    names_by_id: HashMap<JointId, String>,
    ids_by_name: HashMap<String, JointId>,
    bind_transforms: HashMap<JointId, Transform3D>,
}

fn validated_transform(mut transform: Transform3D) -> Result<Transform3D, SkeletonError> {
    let components = [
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
    ];
    if !components.into_iter().all(f64::is_finite) {
        return Err(SkeletonError::NonFiniteTransform);
    }

    let rotation_scale = transform
        .rotation
        .x
        .abs()
        .max(transform.rotation.y.abs())
        .max(transform.rotation.z.abs())
        .max(transform.rotation.w.abs());
    if rotation_scale == 0.0 {
        return Err(SkeletonError::InvalidRotation);
    }
    transform.rotation = transform.rotation.normalized();
    Ok(transform)
}

impl Skeleton {
    /// Creates an empty skeleton.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of joints in the skeleton.
    #[must_use]
    pub fn joint_count(&self) -> usize {
        self.names_by_id.len()
    }

    fn contains_joint(&self, joint: &JointId) -> bool {
        Arc::ptr_eq(&self.identity, &joint.owner) && self.names_by_id.contains_key(joint)
    }

    /// Adds a joint with a local bind transform and optional parent.
    ///
    /// The bind transform is retained separately from the mutable pose.
    /// Invalid names, duplicate names, invalid parents, and non-finite
    /// transforms are rejected before the hierarchy is changed. Rotation
    /// quaternions must be non-zero and are normalized on insertion.
    pub fn add_joint(
        &mut self,
        name: impl Into<String>,
        parent: Option<&JointId>,
        bind_transform: Transform3D,
    ) -> Result<JointId, SkeletonError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(SkeletonError::EmptyName);
        }
        if self.ids_by_name.contains_key(&name) {
            return Err(SkeletonError::DuplicateName);
        }
        let bind_transform = validated_transform(bind_transform)?;
        if let Some(parent_id) = parent {
            if !self.contains_joint(parent_id) {
                return Err(SkeletonError::InvalidJoint);
            }
        }

        let node_id = self.graph.add_node(bind_transform);
        if let Some(parent_id) = parent {
            if let Err(error) = self.graph.set_parent(node_id, Some(parent_id.node)) {
                let _ = self.graph.remove_subtree(node_id);
                return Err(SkeletonError::Graph(error));
            }
        }

        let joint_id = JointId {
            owner: Arc::clone(&self.identity),
            node: node_id,
        };
        let _ = self.names_by_id.insert(joint_id.clone(), name.clone());
        let _ = self.ids_by_name.insert(name, joint_id.clone());
        let _ = self.bind_transforms.insert(joint_id, bind_transform);
        Ok(joint_id)
    }

    /// Looks up a joint by its exact, case-sensitive name.
    #[must_use]
    pub fn joint_id(&self, name: &str) -> Option<JointId> {
        self.ids_by_name.get(name).cloned()
    }

    /// Returns a joint's name.
    pub fn joint_name(&self, joint: &JointId) -> Result<&str, SkeletonError> {
        self.names_by_id
            .get(joint)
            .map(String::as_str)
            .ok_or(SkeletonError::InvalidJoint)
    }

    /// Returns the joint's parent, or None for a root joint.
    pub fn parent(&self, joint: &JointId) -> Result<Option<JointId>, SkeletonError> {
        if !self.contains_joint(joint) {
            return Err(SkeletonError::InvalidJoint);
        }
        self.graph
            .parent(joint.node)
            .map(|parent| parent.map(|node| JointId {
                owner: Arc::clone(&self.identity),
                node,
            }))
            .map_err(SkeletonError::Graph)
    }

    /// Reparents a joint while preserving its local pose and bind transform.
    ///
    /// A cycle or invalid joint leaves the hierarchy unchanged.
    pub fn set_parent(
        &mut self,
        joint: &JointId,
        parent: Option<&JointId>,
    ) -> Result<(), SkeletonError> {
        if !self.contains_joint(joint)
            || parent.is_some_and(|parent_id| !self.contains_joint(parent_id))
        {
            return Err(SkeletonError::InvalidJoint);
        }
        self.graph
            .set_parent(joint.node, parent.map(|parent_id| parent_id.node))
            .map_err(SkeletonError::Graph)
    }

    /// Returns the joint's original local bind transform.
    pub fn bind_transform(&self, joint: &JointId) -> Result<Transform3D, SkeletonError> {
        self.bind_transforms
            .get(joint)
            .copied()
            .ok_or(SkeletonError::InvalidJoint)
    }

    /// Returns the joint's current local pose transform.
    pub fn local_pose(&self, joint: &JointId) -> Result<Transform3D, SkeletonError> {
        if !self.contains_joint(joint) {
            return Err(SkeletonError::InvalidJoint);
        }
        self.graph
            .local_transform(joint.node)
            .map_err(SkeletonError::Graph)
    }

    /// Replaces a joint's current local pose without changing its bind pose.
    pub fn set_local_pose(
        &mut self,
        joint: &JointId,
        transform: Transform3D,
    ) -> Result<(), SkeletonError> {
        if !self.names_by_id.contains_key(&joint) {
            return Err(SkeletonError::InvalidJoint);
        }
        let transform = validated_transform(transform)?;
        self.graph
            .set_local_transform(joint.node, transform)
            .map_err(SkeletonError::Graph)
    }

    /// Restores one joint's local pose to its original bind transform.
    pub fn reset_joint(&mut self, joint: &JointId) -> Result<(), SkeletonError> {
        let bind = self.bind_transform(joint)?;
        self.set_local_pose(joint, bind)
    }

    /// Calculates one joint's world transform from root to leaf.
    pub fn world_transform(&self, joint: &JointId) -> Result<Transform3D, SkeletonError> {
        if !self.names_by_id.contains_key(&joint) {
            return Err(SkeletonError::InvalidJoint);
        }
        self.graph
            .world_transform(joint.node)
            .map_err(SkeletonError::Graph)
    }

    /// Evaluates every joint's world transform in deterministic pre-order.
    ///
    /// Returns a typed error if composition overflows. No joint is silently
    /// omitted from a successful pose result.
    pub fn evaluate_pose(&self) -> Result<Vec<(JointId, Transform3D)>, SkeletonError> {
        let worlds = self.graph.world_transforms();
        if worlds.len() != self.joint_count() {
            return Err(SkeletonError::Graph(SceneGraphError::NumericalOverflow));
        }
        Ok(worlds
            .into_iter()
            .map(|(node, transform)| {
                (
                    JointId {
                        owner: Arc::clone(&self.identity),
                        node,
                    },
                    transform,
                )
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::{Skeleton, SkeletonError};
    use crate::{Quaternion, Transform3D, Vec3};

    fn translated(x: f64, y: f64, z: f64) -> Transform3D {
        Transform3D {
            translation: Vec3::new(x, y, z),
            ..Transform3D::IDENTITY
        }
    }

    #[test]
    fn evaluates_parent_first_world_pose_in_deterministic_order() {
        let mut skeleton = Skeleton::new();
        let root = skeleton
            .add_joint("root", None, translated(1.0, 0.0, 0.0))
            .expect("root");
        let hand = skeleton
            .add_joint("hand", Some(&root), translated(2.0, 0.0, 0.0))
            .expect("hand");
        let finger = skeleton
            .add_joint("finger", Some(&hand), translated(3.0, 0.0, 0.0))
            .expect("finger");

        let pose = skeleton.evaluate_pose().expect("valid pose");
        assert_eq!(
            pose.iter().map(|(joint, _)| joint.clone()).collect::<Vec<_>>(),
            vec![root.clone(), hand.clone(), finger.clone()]
        );
        assert_eq!(
            skeleton
                .world_transform(&finger)
                .expect("finger world")
                .translation,
            Vec3::new(6.0, 0.0, 0.0)
        );
    }

    #[test]
    fn validates_names_parents_and_finite_bind_transforms() {
        let mut skeleton = Skeleton::new();
        assert_eq!(
            skeleton.add_joint("  ", None, Transform3D::IDENTITY),
            Err(SkeletonError::EmptyName)
        );
        let _root = skeleton
            .add_joint("root", None, Transform3D::IDENTITY)
            .expect("root");
        assert_eq!(
            skeleton.add_joint("root", None, Transform3D::IDENTITY),
            Err(SkeletonError::DuplicateName)
        );
        let mut other = Skeleton::new();
        let foreign_root = other
            .add_joint("foreign", None, Transform3D::IDENTITY)
            .expect("foreign root");
        assert_eq!(
            skeleton.add_joint("invalid-parent", Some(&foreign_root), Transform3D::IDENTITY),
            Err(SkeletonError::InvalidJoint)
        );
        assert_eq!(
            skeleton.add_joint("invalid", None, translated(f64::NAN, 0.0, 0.0)),
            Err(SkeletonError::NonFiniteTransform)
        );
        assert_eq!(
            skeleton.add_joint(
                "zero-rotation",
                None,
                Transform3D {
                    rotation: Quaternion {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        w: 0.0,
                    },
                    ..Transform3D::IDENTITY
                }
            ),
            Err(SkeletonError::InvalidRotation)
        );
    }

    #[test]
    fn supports_named_lookup_and_rejects_cycles() {
        let mut skeleton = Skeleton::new();
        let root = skeleton
            .add_joint("root", None, Transform3D::IDENTITY)
            .expect("root");
        let child = skeleton
            .add_joint("child", Some(&root), Transform3D::IDENTITY)
            .expect("child");

        assert_eq!(skeleton.joint_id("child"), Some(child.clone()));
        assert_eq!(skeleton.joint_name(&root), Ok("root"));
        assert_eq!(skeleton.parent(&child), Ok(Some(root)));
        assert_eq!(
            skeleton.set_parent(&root, Some(&child)),
            Err(SkeletonError::Graph(crate::scene::SceneGraphError::Cycle))
        );
        assert_eq!(skeleton.parent(&root), Ok(None));
    }

    #[test]
    fn pose_updates_do_not_overwrite_bind_pose_and_can_be_reset() {
        let mut skeleton = Skeleton::new();
        let bind = translated(1.0, 2.0, 3.0);
        let joint = skeleton.add_joint("joint", None, bind).expect("joint");
        skeleton
            .set_local_pose(joint, translated(9.0, 8.0, 7.0))
            .expect("pose");
        assert_eq!(skeleton.bind_transform(&joint), Ok(bind));
        assert_eq!(
            skeleton.local_pose(&joint).expect("local"),
            translated(9.0, 8.0, 7.0)
        );
        skeleton.reset_joint(&joint).expect("reset");
        assert_eq!(skeleton.local_pose(joint), Ok(bind));
    }

    #[test]
    fn normalizes_nonzero_rotation_quaternions() {
        let mut skeleton = Skeleton::new();
        let joint = skeleton
            .add_joint(
                "joint",
                None,
                Transform3D {
                    rotation: Quaternion {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        w: 2.0,
                    },
                    ..Transform3D::IDENTITY
                },
            )
            .expect("valid rotation");
        assert_eq!(
            skeleton.bind_transform(joint).expect("bind").rotation,
            Quaternion::IDENTITY
        );
        skeleton
            .set_local_pose(
                &joint,
                Transform3D {
                    rotation: Quaternion {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        w: 4.0,
                    },
                    ..Transform3D::IDENTITY
                },
            )
            .expect("pose");
        assert_eq!(
            skeleton.local_pose(joint).expect("local").rotation,
            Quaternion::IDENTITY
        );
    }

    #[test]
    fn rejects_non_finite_pose_updates() {
        let mut skeleton = Skeleton::new();
        let joint = skeleton
            .add_joint("joint", None, Transform3D::IDENTITY)
            .expect("joint");
        assert_eq!(
            skeleton.set_local_pose(&joint, translated(0.0, f64::INFINITY, 0.0)),
            Err(SkeletonError::NonFiniteTransform)
        );
        assert_eq!(skeleton.local_pose(joint), Ok(Transform3D::IDENTITY));
    }

    #[test]
    fn reports_world_transform_overflow_instead_of_dropping_joint() {
        let mut skeleton = Skeleton::new();
        let root = skeleton
            .add_joint("root", None, translated(f64::MAX, 0.0, 0.0))
            .expect("root");
        let child = skeleton
            .add_joint("child", Some(&root), translated(f64::MAX, 0.0, 0.0))
            .expect("child");
        let overflow = SkeletonError::Graph(crate::scene::SceneGraphError::NumericalOverflow);
        assert_eq!(skeleton.world_transform(&child), Err(overflow));
        assert_eq!(skeleton.evaluate_pose(), Err(overflow));
    }

    #[test]
    fn supports_planar_pose_using_xy_and_z_axis_rotation() {
        let mut skeleton = Skeleton::new();
        let joint = skeleton
            .add_joint(
                "planar",
                None,
                Transform3D {
                    rotation: Quaternion::from_axis_angle(
                        Vec3::new(0.0, 0.0, 1.0),
                        std::f64::consts::FRAC_PI_2,
                    ),
                    ..translated(1.0, 2.0, 0.0)
                },
            )
            .expect("planar joint");
        let world = skeleton.world_transform(&joint).expect("world");
        assert_eq!(world.translation, Vec3::new(1.0, 2.0, 0.0));
        assert!((world.rotation.z - std::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-12);
    }
}

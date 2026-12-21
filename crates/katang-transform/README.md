# katang-transform

Renderer-independent 2D and 3D transform primitives for the [Katang](https://github.com/rjaysolamo/Katang) animation engine.

This crate provides typed geometric transform values, including 3D vectors, quaternion rotations, transform interpolation, and an optional scene hierarchy. It does not depend on a graphics API or perform rendering.

## Installation

```bash
cargo add katang-transform
```

## Features

- Typed 2D and 3D transform data.
- Quaternion rotation values, vector rotation, and interpolation.
- Parent-first TRS transform composition.
- Optional scene graph with generational node handles, parent-child relationships, cycle rejection, and subtree removal.
- Deterministic local-to-world transform propagation.

## Transform composition

`Transform3D::compose(child)` treats the receiver as the parent and the argument as the child. Translation is composed by scaling the child translation component-wise by the parent scale, rotating it by the parent rotation, and adding the parent translation. Rotations compose as parent quaternion multiplied by child quaternion. Scales multiply component-wise.

This is a TRS contract, not a full matrix decomposition: combining non-uniform scale and rotation can mathematically produce shear, which is not represented by `Transform3D`.

## Projection matrices

The `projection` module provides a column-major `Mat4` using column vectors.
Matrix multiplication follows `a.multiply(b)`, which applies `b` first and
then `a`. The documented camera convention is right-handed with cameras
looking along negative Z.

`OrthographicProjection` validates finite bounds and near/far distances. `PerspectiveProjection` validates a vertical field of view in radians, a positive width-to-height aspect ratio, and near/far distances. Both projection types explicitly select their clip-space depth interval.
Near and far are positive distances, corresponding to camera-space Z values
`-near` and `-far`. Select `ClipDepthRange::ZeroToOne` or
`ClipDepthRange::NegativeOneToOne` explicitly; the crate does not assume a
graphics API's clip-space depth convention.

These projection primitives are renderer-independent. Perspective projection uses a right-handed negative-Z camera convention and maps depth to the selected clip interval. They do not own a viewport, window, surface, or camera controller.

## Camera view transforms

The `camera` module provides a validated `CameraView` from a world-space position and orientation. It builds the inverse rigid-pose view matrix and composes it with a projection matrix as `projection * view`. Camera poses use the same right-handed, negative-Z-forward convention and column-major matrix contract as the projection module. Camera scale is intentionally excluded; use the scene graph for scaled objects. `CameraView` implements `katang_interpolate::Interpolate`: positions are linearly blended and orientations use shortest-arc quaternion spherical interpolation. Finite progress is clamped to the unit interval; non-finite progress returns the starting pose. The interpolation keeps finite endpoint positions finite even when subtracting opposite extreme values would overflow.

## Scene graph

The `scene` module provides an owned `SceneGraph`. Nodes store a local `Transform3D`, a parent handle, and children in insertion order. New nodes begin as roots. Use `set_parent` to attach, reparent, or detach a node.

Handles contain a private slot index and generation. Removing a subtree invalidates every handle in it; when a slot is reused, its generation changes so stale handles cannot refer to the replacement node. Generation-exhausted slots are retired instead of reused.

`remove_subtree` removes the selected node and all descendants. `depth_first_order` returns a snapshot in pre-order, visiting roots and siblings in insertion order.

`world_transform(node)` calculates one node's world transform by composing its local transform with each ancestor, from root to node. It allocates a temporary list proportional to hierarchy depth. `world_transforms()` calculates every live node in one deterministic depth-first traversal and returns a vector of (node handle, world transform) pairs, allocating one output pair per live node. World transforms are computed on demand; the graph does not maintain a cache, so local-transform or hierarchy mutations cannot leave cached world values stale.


## Skeletal pose hierarchy

The `skeleton` module builds named joints on top of the existing scene graph;
it does not introduce a second hierarchy implementation. Joint names are
unique and case-sensitive, and returned `JointId` handles are local to their
owning skeleton. Each joint retains its original local bind transform while
the current local pose can be updated independently.

Pose evaluation composes parent transforms before child transforms and returns
joints in deterministic depth-first pre-order. A planar rig can use XY
translations, rotations around the Z axis, and unit Z scale. Mesh skinning,
vertex deformation, inverse kinematics, model import, and renderer integration
are not implemented by this module.

```rust
use katang_transform::skeleton::Skeleton;
use katang_transform::{Transform3D, Vec3};

let mut skeleton = Skeleton::new();
let root = skeleton.add_joint("root", None, Transform3D::IDENTITY)?;
let hand = skeleton.add_joint(
    "hand",
    Some(&root),
    Transform3D {
        translation: Vec3::new(1.0, 0.0, 0.0),
        ..Transform3D::IDENTITY
    },
)?;
let pose = skeleton.evaluate_pose()?;
assert_eq!(pose.len(), 2);
assert_eq!(skeleton.joint_id("hand"), Some(hand));
# Ok::<(), katang_transform::skeleton::SkeletonError>(())
```

## Usage

See the [API documentation](https://docs.rs/katang-transform) for constructors, validation rules, and interpolation APIs.

## Related crates

- [katang-interpolate](https://docs.rs/katang-interpolate)
- [katang-tween](https://docs.rs/katang-tween)

## License

MIT OR Apache-2.0.


## Scene graph transform validation

Scene graph nodes accept only finite transform components. `add_node` replaces a non-finite initial transform with `Transform3D::IDENTITY` because node creation is infallible; use `set_local_transform` to update an existing node, which returns `SceneGraphError::NonFiniteTransform` and leaves the graph unchanged for invalid input. `world_transform` reports invalid stored transforms and arithmetic overflow. The infallible bulk `world_transforms` traversal omits nodes whose local or composed world transform is non-finite.

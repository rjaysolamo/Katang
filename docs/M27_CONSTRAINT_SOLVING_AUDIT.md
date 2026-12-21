# M27 Typed Constraint Solving Audit

Issue: [#100 — Add typed constraint solving for coordinated animation](https://github.com/rjaysolamo/Katang/issues/100)

## Scope and decision

KATANG has typed spatial transforms, a hierarchical scene graph, deterministic animation sampling, and a bounded position-constraint graph in `crates/katang-transform/src/constraint.rs`. The current solver is intentionally narrower than a general scene/property solver: it operates on graph-local `Vec3` positions in one shared coordinate space and does not mutate `SceneGraph`.

**Do not turn M27 into a general-purpose optimization or CAD solver.** The implemented first slice is a bounded, deterministic, one-pass position graph. It supports alignment and fixed Euclidean distance with explicit coordinate-space and degeneracy behavior. Iterative convergence, look-at orientation, and implicit scene-property writes remain deferred.

## Existing implementation

### Spatial values and transforms

In `crates/katang-transform/src/lib.rs`:

- `Vec3`, `Quaternion`, and `Transform3D` provide renderer-independent spatial values.
- Quaternion operations normalize rotations and provide composition, vector rotation, and shortest-arc spherical interpolation.
- Transform composition already defines how parent and child transforms combine.
- The math types are reusable inputs/outputs; they do not represent constraints or retain dependency metadata.

### Scene hierarchy

In `crates/katang-transform/src/scene.rs`:

- `SceneGraph` owns nodes and local transforms.
- `NodeId` is graph-local and generation-checked.
- Parent/child relationships preserve insertion order.
- `set_parent` rejects self-ancestor cycles and leaves the graph unchanged on invalid input.
- `depth_first_order` and `world_transforms` provide deterministic traversal.
- `world_transform` composes transforms from root to node.

This is a tree hierarchy, not a general constraint dependency graph. Its cycle check prevents parent-child hierarchy cycles; it does not detect cycles among arbitrary value dependencies. Constraint solving should not silently change scene parenting or duplicate scene storage.

### Animation and scheduling

- `katang-tween` samples typed values from caller-provided timestamps.
- `katang-keyframes` samples ordered typed tracks with deterministic segment selection and playback.
- `katang-scheduler` drives homogeneous animation types using stable handles and a host-provided timestamp.
- `katang-timeline` starts contained animations at configured offsets.

These components determine animated values and when they are sampled. None defines precedence when multiple relationships attempt to write the same property, nor a dependency order between constrained outputs.

## Implemented constraint contract

In `crates/katang-transform/src/constraint.rs`:

- `ConstraintGraph` owns up to 1,024 finite `Vec3` positions and up to 256 constraints.
- `PositionId` is a graph-local typed handle; invalid indices are rejected.
- `align(source, target)` copies a source position to its target.
- `set_distance(anchor, target, distance)` places the target at a finite,
  non-negative Euclidean distance from the anchor in the graph's shared
  coordinate space. For a positive distance, direction comes from the target's
  current position away from the anchor after dependencies have been evaluated.
  For a positive distance, a coincident pair has no direction and returns
  `DegenerateDirection`; zero distance collapses a distinct target handle to
  the anchor without requiring a direction. A constraint cannot target its
  own anchor handle.
- Each target has at most one writer. This avoids implicit last-writer-wins
  behavior.
- `solve` uses a stable topological order. Among ready constraints, insertion
  order is the tie-break. Dependency cycles fail before evaluation.
- Evaluation writes into temporary position storage and commits only after the
  complete pass succeeds. Invalid values and numerical overflow do not leave
  partial updates.
- The fixed-distance direction calculation scales its vector before measuring
  length. It must preserve valid subnormal directions and vectors whose
  mathematical length exceeds the finite `f64` range; it also avoids
  overflowing endpoint subtraction where a finite direction can still be
  calculated.

The graph deliberately does not write into `SceneGraph`, represent rotation or
scale constraints, or run iterative convergence. Applications explicitly copy
the resulting position values into their own scene/application state.

## Capability boundary

| Capability | Current support | Remaining boundary |
| --- | --- | --- |
| Typed spatial values | `Vec3`, `Quaternion`, `Transform3D` | No generic property-value system |
| Hierarchical transforms | `SceneGraph` with deterministic traversal | Constraint graph does not mutate scene hierarchy |
| Position references | Graph-local `PositionId` handles | No cross-graph references |
| Constraint relationships | Alignment and fixed Euclidean distance | No look-at, rotation, scale, or arbitrary callbacks |
| Dependency ordering | Stable one-pass topological evaluation | No iterative solver or convergence policy |
| Writer precedence | Duplicate writers rejected | No priorities or last-writer-wins |
| Failure atomicity | Temporary output buffer; commit on full success | No partial-result mode |
| Work bounds | 1,024 positions and 256 constraints | Limits are fixed constants in this initial API |

## Tests and validation

The constraint module covers:

- Stable evaluation order for independent and chained constraints.
- Cycle and duplicate-writer rejection.
- Invalid handles, non-finite inputs, invalid distances, and degenerate directions.
- Atomic failure without partial output mutation.
- Repeatable, idempotent solves.
- Position and constraint capacity limits.
- Alignment and fixed-distance coordinate-space semantics.
- Subnormal directions, oversized vector lengths, and endpoint subtraction
  overflow for fixed-distance normalization.

Scene hierarchy tests remain separate and continue to cover parent cycles,
generational handles, deterministic traversal, and transform composition.

## Verification status

The initial bounded position solver is implemented in the shared `katang-transform` crate. This branch hardens fixed-distance normalization for extreme finite and subnormal values and adds regression tests. No dependency or platform API is added. CI is the verification source; no local Cargo command is claimed.

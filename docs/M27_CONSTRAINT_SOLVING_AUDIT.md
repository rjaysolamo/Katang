# M27 Typed Constraint Solving Audit

Issue: [#100 — Add typed constraint solving for coordinated animation](https://github.com/rjaysolamo/Katang/issues/100)

## Scope and decision

KATANG already has typed spatial transforms, a hierarchical scene graph, and deterministic animation sampling. It does not currently have a constraint representation, a dependency graph between constrained values, or a solver/evaluation contract.

**Do not turn M27 into a general-purpose optimization or CAD solver.** The first implementation should be a bounded, deterministic, one-pass constraint graph for explicitly defined relationships. Iterative convergence and geometric constraints with ambiguous semantics should remain out of the first slice.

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

## Capability boundary

| Capability | Existing KATANG support | M27 gap |
| --- | --- | --- |
| Typed 3D position and rotation | `Vec3`, `Quaternion`, `Transform3D` | Reuse as constraint values |
| Hierarchical parent/child transforms | `SceneGraph` | Do not duplicate |
| Deterministic hierarchy traversal | Stable depth-first order | General dependency ordering |
| Hierarchy cycle rejection | `SceneGraph::set_parent` | Constraint dependency cycle detection |
| Animated typed values | Tween and keyframe tracks | Define constraint inputs/outputs |
| Property write precedence | Not defined | Reject conflicting writers or define explicit priority |
| Constraint evaluation | Not present | Typed, bounded evaluation contract |
| Iterative convergence | Not present | Defer until a concrete need and policy exist |

## Recommended first implementation boundary

1. Keep the solver independent of renderer and platform crates. Reuse existing transform types rather than adding another scene graph.
2. Represent constraint references with typed, graph-scoped handles. Do not use property-name strings as runtime identifiers.
3. Make each constraint declare its read dependencies and exactly one output. Reject duplicate writers for the same output in the initial model; implicit last-writer-wins behavior would make results depend on insertion order.
4. Build a deterministic dependency order. Use a documented stable tie-break (for example, insertion order among currently ready nodes) and reject cycles with a typed error before applying any outputs.
5. Evaluate a single pass in that order. Bound the number of constraints and dependency edges at construction or insertion; do not hide unbounded iterative loops inside `solve`.
6. Calculate outputs into temporary storage and commit only after the complete pass succeeds. Invalid inputs or numerical overflow must not leave a partially updated set of constrained values.
7. Start with a relationship whose semantics are unambiguous, such as aligning one typed position component to another in the same coordinate space. Fixed distance needs an explicit coincident-point policy and coordinate-space definition; look-at needs a forward-axis, up-axis, handedness, and degenerate-direction policy. Defer those until those contracts are explicit.
8. Do not add tolerances or convergence settings to a one-pass solver. If a later iterative constraint type is justified, define its iteration cap, convergence test, tolerance units, and non-convergence result as part of that separate design.

## Tests required before expanding the model

- Stable evaluation order for independent and chained constraints.
- Cycles and duplicate output writers fail explicitly.
- Invalid handles and non-finite values fail without partial output mutation.
- Same graph and input values produce identical outputs.
- Constraint and dependency-edge limits are enforced.
- A minimal supported constraint demonstrates the documented coordinate-space semantics.
- Scene hierarchy behavior and existing transform composition remain unchanged.

## Verification status

This is a source audit and documentation-only contribution. No Rust source, public API, dependency, or runtime behavior is changed. No local Rust checks were run for this documentation-only slice; CI is the validation source.

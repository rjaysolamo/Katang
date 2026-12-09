# katang-transform

Renderer-independent 2D and 3D transform primitives for the [Katang](https://github.com/rjaysolamo/Katang) animation engine.

This crate provides typed geometric transform values, including 3D vectors, quaternion rotations, transform interpolation, and an optional scene hierarchy. It does not depend on a graphics API or perform rendering.

## Installation

```bash
cargo add katang-transform
```

## Features

- Typed 2D and 3D transform data.
- Quaternion rotation values and interpolation.
- Renderer-independent transform composition.
- Optional scene graph with generational node handles, parent-child relationships, cycle rejection, and subtree removal.

## Scene graph

The `scene` module provides an owned `SceneGraph`. Nodes store a local `Transform3D`, a parent handle, and children in insertion order. New nodes begin as roots. Use `set_parent` to attach, reparent, or detach a node.

Handles contain a private slot index and generation. Removing a subtree invalidates every handle in it; when a slot is reused, its generation changes so stale handles cannot refer to the replacement node. Generation-exhausted slots are retired instead of reused.

`remove_subtree` removes the selected node and all descendants. `depth_first_order` returns a snapshot in pre-order, visiting roots and siblings in insertion order. Hierarchy operations do not calculate world transforms yet; local-to-world propagation is a separate follow-up.

## Usage

See the [API documentation](https://docs.rs/katang-transform) for constructors, validation rules, and interpolation APIs.

## Related crates

- [katang-interpolate](https://docs.rs/katang-interpolate)
- [katang-tween](https://docs.rs/katang-tween)

## License

MIT OR Apache-2.0.

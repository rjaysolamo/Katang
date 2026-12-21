# katang-render

Backend-independent rendering contracts and a deterministic CPU reference renderer for the [Katang](https://github.com/rjaysolamo/Katang) Rust animation engine.

This crate defines rendering data and backend contracts separately from platform-specific graphics APIs. Its CPU renderer provides a correctness-oriented reference implementation.

## Installation

```bash
cargo add katang-render
```

## Features

- Backend-independent draw commands and render frame data.
- Deterministic CPU reference renderer.
- Basic target clearing, filled rectangles, clipping, and alpha compositing.
- Host-owned frame timing and platform integration boundaries.
- Validated asset descriptors, explicit host-managed loading states, and bounded LRU resource caching.

## Usage

See the [API documentation](https://docs.rs/katang-render) and workspace examples for creating frames and rendering with the CPU backend.

## Design boundary

The CPU renderer is a correctness baseline, not a performance renderer. GPU acceleration and native surface integration belong to backend implementations. Asset loading remains host-owned: `AssetLoadState<T, E>` represents `NotLoaded`, `Loading`, `Ready`, and typed `Failed` outcomes without starting I/O or requiring an async runtime. `AssetCache` bounds retained entry count and caller-declared payload bytes; it does not account for decoded or GPU allocations.

## Related crates

- [katang-visual](https://docs.rs/katang-visual)
- [katang-runtime](https://docs.rs/katang-runtime)

## License

MIT OR Apache-2.0.

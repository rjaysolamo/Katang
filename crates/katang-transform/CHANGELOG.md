# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.3](https://github.com/rjaysolamo/Katang/compare/katang-transform-v0.1.0...katang-transform-v0.1.3) - 2026-12-21

### Added

- *(transform)* add fixed-distance constraints
- *(transform)* export position constraints
- *(transform)* add bounded position constraint graph
- *(transform)* interpolate validated camera views
- *(transform)* export camera view module
- *(transform)* add validated camera view transforms
- *(transform)* add validated perspective projection
- *(transform)* expose projection module
- *(transform)* add typed orthographic projection primitives
- *(scene)* propagate world transforms through hierarchy
- *(transform)* add TRS transform composition
- *(scene)* expose scene graph module
- *(scene)* add generational scene graph hierarchy

### Fixed

- *(transform)* stabilize vector normalization for extreme values
- *(transform)* validate scene graph transform propagation
- *(transform)* stabilize quaternion normalization for extreme values
- *(transform)* correct fixed-distance dependency test
- *(transform)* remove duplicate constraint errors
- *(transform)* satisfy rustfmt check
- *(transform)* format position constraint module
- *(transform)* preserve insertion-order ready queue
- *(transform)* reject camera orientation magnitude overflow
- *(transform)* reject orthographic projection overflow
- *(transform)* correct camera overflow test and formatting
- *(transform)* map perspective depth ranges correctly
- *(transform)* match rustfmt array layout
- *(transform)* correct projection test precision and formatting
- *(transform)* tighten orthographic depth validation
- *(scene)* remove unused test import
- *(scene)* clarify graph-local node handles

### Other

- Merge pull request #182 from rjaysolamo/chore/rust-2024-edition
- apply Rust 2024 formatting in crates/katang-transform/src/lib.rs
- *(transform)* verify constraint solve atomicity and repeatability
- *(transform)* format fixed-distance test
- *(transform)* apply rustfmt to camera interpolation
- *(transform)* document camera pose interpolation
- *(transform)* exercise orthographic coefficient overflow
- *(transform)* satisfy camera test formatting
- *(transform)* fix camera module formatting
- *(transform)* correct perspective depth expectation
- *(transform)* document camera view transforms
- *(transform)* fix perspective projection formatting
- *(transform)* apply Rust formatting to perspective projection
- *(transform)* document perspective projection
- *(transform)* simplify matrix multiplication loops
- *(transform)* document projection conventions
- *(release)* update crate versions
- *(release)* update crate versions
- *(scene)* apply rustfmt formatting
- *(transform)* apply rustfmt formatting
- *(transform)* clarify quaternion composition order
- *(scene)* document world transform propagation
- *(scene)* assert LIFO slot reuse correctly
- *(scene)* apply rustfmt layout
- *(scene)* document hierarchy contract
- *(katang-transform)* include crate README in package
- *(katang-transform)* add crate README

## [0.1.2](https://github.com/rjaysolamo/Katang/compare/katang-transform-v0.1.0...katang-transform-v0.1.2) - 2026-12-11

### Added

- *(scene)* propagate world transforms through hierarchy
- *(transform)* add TRS transform composition
- *(scene)* expose scene graph module
- *(scene)* add generational scene graph hierarchy

### Fixed

- *(scene)* remove unused test import
- *(scene)* clarify graph-local node handles

### Other

- *(release)* update crate versions
- *(scene)* apply rustfmt formatting
- *(transform)* apply rustfmt formatting
- *(transform)* clarify quaternion composition order
- *(scene)* document world transform propagation
- *(scene)* assert LIFO slot reuse correctly
- *(scene)* apply rustfmt layout
- *(scene)* document hierarchy contract
- *(katang-transform)* include crate README in package
- *(katang-transform)* add crate README

## [0.1.1](https://github.com/rjaysolamo/Katang/compare/katang-transform-v0.1.0...katang-transform-v0.1.1) - 2026-12-10

### Added

- *(scene)* propagate world transforms through hierarchy
- *(transform)* add TRS transform composition
- *(scene)* expose scene graph module
- *(scene)* add generational scene graph hierarchy

### Fixed

- *(scene)* remove unused test import
- *(scene)* clarify graph-local node handles

### Other

- *(scene)* apply rustfmt formatting
- *(transform)* apply rustfmt formatting
- *(transform)* clarify quaternion composition order
- *(scene)* document world transform propagation
- *(scene)* assert LIFO slot reuse correctly
- *(scene)* apply rustfmt layout
- *(scene)* document hierarchy contract
- *(katang-transform)* include crate README in package
- *(katang-transform)* add crate README

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.3](https://github.com/rjaysolamo/Katang/compare/katang-wasm-v0.1.2...katang-wasm-v0.1.3) - 2026-12-21

### Added

- *(wasm)* expose coordinated frame request state
- *(wasm)* export coordinated browser host
- *(wasm)* coordinate browser runtime and canvas lifecycle
- *(wasm)* execute frames on browser Canvas 2D
- *(wasm)* export Rust Canvas 2D browser host
- *(wasm)* add target-specific browser bindings
- *(wasm)* expose browser surface lifecycle
- *(wasm)* add browser canvas surface lifecycle
- *(wasm)* expose Canvas 2D command adapter
- *(wasm)* add host-independent Canvas 2D command translation
- *(wasm)* forward browser frame timestamps
- *(wasm)* add browser host adapter crate

### Fixed

- *(wasm)* configure Chrome for headless CI
- *(wasm)* document browser integration test crate
- *(wasm)* validate surface before resizing canvas
- *(wasm)* gate browser frame demand on renderable surface
- *(wasm)* apply rustfmt to browser host coordinator
- *(wasm)* format Canvas 2D host implementation
- *(wasm)* format browser host module exports
- *(wasm)* format browser surface lifecycle tests
- *(wasm)* satisfy workspace rustfmt
- *(wasm)* format Canvas 2D adapter
- *(wasm)* declare visual color dependency
- *(wasm)* preserve browser runtime while exposing Canvas adapter
- *(wasm)* apply rustfmt to frame adapter
- *(wasm)* disambiguate runtime error formatting

### Other

- apply Rust 2024 formatting in crates/katang-wasm/tests/browser_canvas.rs
- *(release)* update crate versions
- clarify public API module boundaries
- *(release)* update crate versions
- *(wasm)* document real-browser integration test
- *(wasm)* add browser integration test dependencies
- *(wasm)* add real browser canvas integration test
- *(wasm)* explain browser frame demand gating
- *(wasm)* describe coordinated frame scheduling
- *(wasm)* document coordinated browser host
- *(wasm)* document Rust Canvas 2D host
- *(wasm)* document browser surface lifecycle
- *(wasm)* retain timestamp validation guidance
- *(wasm)* document Canvas 2D command boundary
- *(wasm)* document browser host boundary

## [0.1.2](https://github.com/rjaysolamo/Katang/compare/katang-wasm-v0.1.1...katang-wasm-v0.1.2) - 2026-12-11

### Added

- *(wasm)* expose coordinated frame request state
- *(wasm)* export coordinated browser host
- *(wasm)* coordinate browser runtime and canvas lifecycle
- *(wasm)* execute frames on browser Canvas 2D
- *(wasm)* export Rust Canvas 2D browser host
- *(wasm)* add target-specific browser bindings
- *(wasm)* expose browser surface lifecycle
- *(wasm)* add browser canvas surface lifecycle
- *(wasm)* expose Canvas 2D command adapter
- *(wasm)* add host-independent Canvas 2D command translation
- *(wasm)* forward browser frame timestamps
- *(wasm)* add browser host adapter crate

### Fixed

- *(wasm)* configure Chrome for headless CI
- *(wasm)* document browser integration test crate
- *(wasm)* validate surface before resizing canvas
- *(wasm)* gate browser frame demand on renderable surface
- *(wasm)* apply rustfmt to browser host coordinator
- *(wasm)* format Canvas 2D host implementation
- *(wasm)* format browser host module exports
- *(wasm)* format browser surface lifecycle tests
- *(wasm)* satisfy workspace rustfmt
- *(wasm)* format Canvas 2D adapter
- *(wasm)* declare visual color dependency
- *(wasm)* preserve browser runtime while exposing Canvas adapter
- *(wasm)* apply rustfmt to frame adapter
- *(wasm)* disambiguate runtime error formatting

### Other

- clarify public API module boundaries
- *(release)* update crate versions
- *(wasm)* document real-browser integration test
- *(wasm)* add browser integration test dependencies
- *(wasm)* add real browser canvas integration test
- *(wasm)* explain browser frame demand gating
- *(wasm)* describe coordinated frame scheduling
- *(wasm)* document coordinated browser host
- *(wasm)* document Rust Canvas 2D host
- *(wasm)* document browser surface lifecycle
- *(wasm)* retain timestamp validation guidance
- *(wasm)* document Canvas 2D command boundary
- *(wasm)* document browser host boundary

## [0.1.1](https://github.com/rjaysolamo/Katang/compare/katang-wasm-v0.1.0...katang-wasm-v0.1.1) - 2026-12-10

### Added

- *(wasm)* expose coordinated frame request state
- *(wasm)* export coordinated browser host
- *(wasm)* coordinate browser runtime and canvas lifecycle
- *(wasm)* execute frames on browser Canvas 2D
- *(wasm)* export Rust Canvas 2D browser host
- *(wasm)* add target-specific browser bindings
- *(wasm)* expose browser surface lifecycle
- *(wasm)* add browser canvas surface lifecycle
- *(wasm)* expose Canvas 2D command adapter
- *(wasm)* add host-independent Canvas 2D command translation
- *(wasm)* forward browser frame timestamps
- *(wasm)* add browser host adapter crate

### Fixed

- *(wasm)* configure Chrome for headless CI
- *(wasm)* document browser integration test crate
- *(wasm)* validate surface before resizing canvas
- *(wasm)* gate browser frame demand on renderable surface
- *(wasm)* apply rustfmt to browser host coordinator
- *(wasm)* format Canvas 2D host implementation
- *(wasm)* format browser host module exports
- *(wasm)* format browser surface lifecycle tests
- *(wasm)* satisfy workspace rustfmt
- *(wasm)* format Canvas 2D adapter
- *(wasm)* declare visual color dependency
- *(wasm)* preserve browser runtime while exposing Canvas adapter
- *(wasm)* apply rustfmt to frame adapter
- *(wasm)* disambiguate runtime error formatting

### Other

- *(wasm)* document real-browser integration test
- *(wasm)* add browser integration test dependencies
- *(wasm)* add real browser canvas integration test
- *(wasm)* explain browser frame demand gating
- *(wasm)* describe coordinated frame scheduling
- *(wasm)* document coordinated browser host
- *(wasm)* document Rust Canvas 2D host
- *(wasm)* document browser surface lifecycle
- *(wasm)* retain timestamp validation guidance
- *(wasm)* document Canvas 2D command boundary
- *(wasm)* document browser host boundary

# katang-style

Typed, renderer-independent styling primitives for KATANG.

M1 provides validated lengths, edge values, borders, display hints, and a
composable Style builder. Colors and opacity reuse katang-visual.

## Scope

- Pure Rust typed styling data.
- No arbitrary CSS strings, unsafe code, platform APIs, UI framework, or browser dependency.
- No CSS parser, selector engine, cascade, layout calculation, or renderer.

A host application or future adapter translates these values into its
rendering system. This crate does not claim that a host renderer can avoid its
underlying styling technology.

M1 is the foundation only. Themes, typography, layout resolution, responsive
rules, component presets, and framework adapters are future milestones.

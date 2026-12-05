# katang-style

Typed, renderer-independent styling primitives for KATANG.

## M1 — Styling foundation

- Validated finite lengths and typed units.
- Four-sided spacing values, borders, display hints, and composable styles.
- Reuses `katang-visual` color and opacity values.

## M2 — Semantic themes

- Typed semantic color roles shared by components and renderers.
- Built-in light and dark palettes.
- Custom themes through `Theme::new`.
- Explicit variant selection with `Theme::for_variant`.

```rust
use katang_style::{Theme, ThemeVariant};

let light = Theme::for_variant(ThemeVariant::Light);
let dark = Theme::dark();

let action_color = light.colors.primary;
let canvas_color = dark.colors.background;
```

## Boundaries

This crate remains pure Rust and renderer-independent. It does not parse CSS,
perform layout, access platform APIs, or depend on a UI framework. A host
renderer or adapter is responsible for translating these typed values into
its own rendering system.

Typography, layout resolution, responsive rules, component presets, and
framework adapters remain separate future work.

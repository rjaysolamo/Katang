# katang-style

Typed, renderer-independent styling primitives for KATANG.

## M1 — Styling foundation

- Validated finite lengths and typed units.
- Four-sided spacing values, borders, display hints, and composable styles.
- Reuses `katang_visual::Color` and `Opacity`.

## M2 — Semantic themes

- Typed semantic color roles shared by components and renderers.
- Built-in light and dark palettes.
- Custom themes through `Theme::new`.
- Explicit variant selection with `Theme::for_variant`.

## M3 — Typography primitives

- Typed font weights (100–900), normal/italic styles, and text alignment.
- Font size, line height, and letter spacing use the shared `Length` type.
- Optional text color and builder/accessor APIs.

```rust
use katang_style::{FontWeight, Length, TextAlign, TextStyle};

let heading = TextStyle::new()
    .font_size(Length::rem(2.0)?)
    .font_weight(FontWeight::Bold)
    .align(TextAlign::Start);
# Ok::<(), katang_style::LengthError>(())
```

## M4 — Layout properties

- Typed flex direction, wrapping, item alignment, and main-axis distribution.
- Non-negative, unit-preserving shared, row, and column gaps.
- Composable `LayoutStyle` values with optional overrides.
- Layout properties describe intent; they do not calculate geometry or render.

```rust
use katang_style::{FlexDirection, Gap, LayoutStyle, Length};

let layout = LayoutStyle::new()
    .direction(FlexDirection::Row)
    .gap(Gap::new(Length::px(12.0)?)?);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Boundaries

This crate remains pure Rust and renderer-independent. It does not parse CSS,
perform layout, load fonts, shape text, rasterize glyphs, access platform APIs,
or depend on a UI framework. A host renderer is responsible for translating
these typed values into its own text and rendering system.

Typography tokens describe intent; they do not guarantee that a particular
font, glyph, or line-break result is available on every platform.

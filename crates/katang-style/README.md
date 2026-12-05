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
# Ok::<(), katang_style::LayoutError>(())
```

## M5 — Responsive values

- Generic `Responsive<T>` values support existing style, typography, and layout types.
- Breakpoints use validated, non-negative logical pixel widths supplied by the host.
- Values resolve deterministically to the greatest matching minimum width.
- Breakpoints are sorted on insertion and duplicate thresholds are rejected.
- No window measurement, media-query generation, layout calculation, or platform API access.

```rust
use katang_style::{Breakpoint, FlexDirection, LayoutStyle, Responsive};

let layout = Responsive::new(LayoutStyle::new().direction(FlexDirection::Column))
    .at(
        Breakpoint::new(600.0)?,
        LayoutStyle::new().direction(FlexDirection::Row),
    )?;
let selected = layout.resolve(720.0)?;
# Ok::<(), katang_style::ResponsiveError>(())
```

## M6 — Reusable component style primitives

- `ComponentStyle` groups optional container, typography, and layout values.
- `ButtonStyle` carries a typed semantic variant: primary, secondary, outline, or destructive.
- `CardStyle` groups reusable card properties.
- `InputStyle` carries an explicit default, focused, disabled, or error state.
- Component bundles reuse existing typed values and remain renderer-independent.
- Variants and states express intent; they do not implement interaction, theme resolution, or platform rendering.

```rust
use katang_style::{
    ButtonStyle, ButtonVariant, ComponentStyle, Display, Style, TextAlign, TextStyle,
};

let button = ButtonStyle::new(
    ButtonVariant::Primary,
    ComponentStyle::new()
        .style(Style::new().display(Display::Flex))
        .text(TextStyle::new().align(TextAlign::Center)),
);

assert_eq!(button.variant(), ButtonVariant::Primary);
```

## Style M7 — Component state transitions

- `StyleTransition<T>` connects component-property changes to KATANG's shared tween, easing, and interpolation primitives.
- `TransitionSpec` defines duration, optional delay, and easing.
- Hosts provide monotonic timestamps; the crate creates no clocks, timers, threads, or platform resources.
- Transitions support play, pause, resume, cancel, reset, deterministic sampling, and interruption retargeting from the sampled current value.
- Retargeting rejects non-finite timestamps without changing the active transition.
- Generic values are limited to types implementing `katang_interpolate::Interpolate` (currently `f32`, `f64`, and `Point2`).

```rust
use katang_easing::Ease;
use katang_style::{StyleTransition, TransitionSpec};

let mut opacity = StyleTransition::new(
    0.0_f64,
    1.0,
    TransitionSpec::new(180.0, Ease::OutCubic),
);
opacity.play(0.0);
let sample = opacity.tick(90.0);
assert_eq!(sample.map(|frame| frame.value), Some(0.875));
# Ok::<(), katang_style::TransitionError>(())
```

## Style M8 — Explicit typed style composition

- `Style::overlay`, `TextStyle::overlay`, and `LayoutStyle::overlay` combine partial values field by field.
- `ComponentStyle::overlay` combines populated groups and merges their individual properties.
- The receiver is the base; values present in the overlay take precedence; unspecified overlay values preserve the base.
- Composition is deterministic, value-based, and allocation-free.

```rust
use katang_style::{Display, Style};

let base = Style::new().display(Display::Block);
let emphasis = Style::new().display(Display::Flex);
let resolved = base.overlay(emphasis);
assert_eq!(resolved.display_value(), Some(Display::Flex));
```

This is explicit composition requested by the caller, not an implicit cascade,
selector system, inheritance tree, or global mutable style registry.

## Boundaries

This crate remains pure Rust and renderer-independent. It does not parse CSS,
perform layout, load fonts, shape text, rasterize glyphs, access platform APIs,
or depend on a UI framework. A host renderer is responsible for translating
these typed values into its own text and rendering system.

Typography tokens describe intent; they do not guarantee that a particular
font, glyph, or line-break result is available on every platform.

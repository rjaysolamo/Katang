# katang-text-animation

Renderer-independent text grouping and deterministic stagger timing for KATANG.

This crate consumes glyph ranges supplied by an external shaping/layout stack. It does not load fonts, shape text, rasterize glyphs, render, or own an animation clock.

## Example

```rust
use katang_text_animation::{
    GlyphRange, StaggerDirection, TextAnimationPlan, TextGrouping, TextLayout,
};

let layout = TextLayout::new(
    5,
    vec![
        GlyphRange::new(0, 1)?,
        GlyphRange::new(1, 2)?,
        GlyphRange::new(2, 3)?,
        GlyphRange::new(3, 4)?,
        GlyphRange::new(4, 5)?,
    ],
    vec![GlyphRange::new(0, 2)?, GlyphRange::new(2, 5)?],
    vec![GlyphRange::new(0, 5)?],
)?;

let plan = TextAnimationPlan::new(
    TextGrouping::Word,
    60.0,
    StaggerDirection::Forward,
)?;

let first_glyph_start = plan.start_time_for_glyph(&layout, 0, 1_000.0)?;
let third_glyph_start = plan.start_time_for_glyph(&layout, 2, 1_000.0)?;
assert_eq!(first_glyph_start, Some(1_000.0));
assert_eq!(third_glyph_start, Some(1_060.0));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The host applies each calculated start time to its existing tween, spring, or keyframe animation. Character clusters, words, and lines must be supplied as ordered, gap-free glyph ranges from the external text layout.

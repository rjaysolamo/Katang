# katang-layout

Deterministic, renderer-independent layout geometry for KATANG.

The first version provides a measured-child linear layout primitive. It consumes the existing katang_style::LayoutStyle and does not duplicate its direction, alignment, justification, wrapping, or gap types.

## Coordinate and sizing contract

- Coordinates and dimensions are logical pixels represented by finite f64 values.
- The origin is the top-left corner; positive X points right and positive Y points down.
- Constraints define inclusive minimum and maximum container dimensions.
- Child sizes are measured inputs. This crate does not measure text, shape fonts, load assets, or infer intrinsic sizes.
- The resulting container size is the clamped natural size of its children and gaps.
- Gap lengths must use pixels in this first version. rem and percentage gaps return an explicit unsupported-unit error.
- Wrapping is described by katang-style but not implemented yet and returns an explicit unsupported-layout error.
- Reverse directions reverse placement order without changing input identity.

No renderer, platform API, UI framework, CSS parser, DOM, or unsafe code is used.

## Example

```rust
use katang_layout::{Constraints, LinearLayout, Size};
use katang_style::{AlignItems, FlexDirection, LayoutStyle};

let style = LayoutStyle::new()
    .direction(FlexDirection::Row)
    .align_items(AlignItems::Center);

let result = LinearLayout::layout(
    style,
    Constraints::unbounded(),
    &[Size::new(40.0, 20.0), Size::new(30.0, 10.0)],
)?;

assert_eq!(result.children()[1].x, 40.0);
# Ok::<(), katang_layout::LayoutError>(())
```

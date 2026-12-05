//! Renders a small sample frame with the CPU reference backend.

use katang_render::{
    CpuRenderer, DrawCommand, Rect, RenderBackend, RenderError, RenderFrame, RenderSize,
};
use katang_visual::Color;

fn main() -> Result<(), RenderError> {
    let mut renderer = CpuRenderer::new(RenderSize::new(320, 200))?;
    let mut frame = RenderFrame::new();

    frame.push(DrawCommand::Clear(Color::new(0.04, 0.06, 0.10, 1.0)));
    frame.push(DrawCommand::FillRect {
        rect: Rect::new(24.0, 24.0, 180.0, 112.0),
        color: Color::new(0.15, 0.55, 0.95, 0.9),
    });

    let output = renderer.render(&frame)?;
    println!(
        "Rendered {} x {} pixels",
        output.size().width,
        output.size().height
    );
    Ok(())
}

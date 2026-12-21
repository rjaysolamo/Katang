//! End-to-end browser tests for the WebAssembly Canvas 2D host.

#![cfg(target_arch = "wasm32")]

use katang_render::{DrawCommand, Rect, RenderFrame, RenderSize};
use katang_runtime::{FrameCallback, FrameStep};
use katang_visual::Color;
use katang_wasm::{BrowserHost, Canvas2DFrame};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

#[derive(Debug, Default)]
struct KeepRunning;

impl FrameCallback for KeepRunning {
    fn on_frame(&mut self, _step: FrameStep) -> bool {
        true
    }
}

#[wasm_bindgen_test]
fn browser_host_executes_canvas_commands_and_tracks_surface_lifecycle() {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .expect("browser document is available");
    let canvas = document
        .create_element("canvas")
        .expect("canvas element can be created")
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .expect("created element is a canvas");
    canvas.set_width(16);
    canvas.set_height(16);
    document
        .body()
        .expect("document body is available")
        .append_child(&canvas)
        .expect("canvas can be attached to the document");

    let mut host = BrowserHost::new(canvas.clone(), KeepRunning::default())
        .expect("browser canvas host can be created");
    assert!(host.is_renderable());
    host.start().expect("renderable canvas can start");
    assert!(host.frame_requested());
    assert!(
        host.on_animation_frame(1.0)
            .expect("browser timestamp is accepted")
    );

    let mut render_frame = RenderFrame::new();
    render_frame.push(DrawCommand::Clear(Color::BLACK));
    render_frame.push(DrawCommand::FillRect {
        rect: Rect::new(2.0, 2.0, 4.0, 4.0),
        color: Color::WHITE,
    });
    let frame = Canvas2DFrame::translate(&render_frame, RenderSize::new(16, 16))
        .expect("render frame translates");
    host.render(&frame)
        .expect("commands execute on the browser canvas");

    let context = canvas
        .get_context("2d")
        .expect("canvas context lookup succeeds")
        .expect("canvas has a 2D context")
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .expect("context is Canvas 2D");
    let pixel = context
        .get_image_data(3.0, 3.0, 1.0, 1.0)
        .expect("rendered pixel can be read");
    assert_eq!(&pixel.data().0[..4], &[255, 255, 255, 255]);

    host.resize(0, 0)
        .expect("zero-sized resize is a valid suspended surface");
    assert!(!host.frame_requested());
    assert!(!host.is_renderable());

    host.resize(16, 16)
        .expect("non-zero resize restores the surface");
    assert!(host.frame_requested());
    assert!(host.is_renderable());

    host.detach().expect("canvas can be detached");
    assert!(!host.frame_requested());
    assert!(!host.is_renderable());

    document
        .body()
        .expect("document body remains available")
        .remove_child(&canvas)
        .expect("canvas can be removed from the document");
}

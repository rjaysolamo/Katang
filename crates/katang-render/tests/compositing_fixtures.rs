//! Deterministic CPU reference fixtures for straight-alpha compositing.

use katang_render::{
    CpuRenderer, DrawCommand, Pixel, Rect, RenderBackend, RenderFrame, RenderSize,
};
use katang_visual::Color;

fn to_color(pixel: Pixel) -> Color {
    Color::new(
        f64::from(pixel.red) / 255.0,
        f64::from(pixel.green) / 255.0,
        f64::from(pixel.blue) / 255.0,
        f64::from(pixel.alpha) / 255.0,
    )
}

fn render_one_pixel(commands: &[DrawCommand]) -> Pixel {
    let mut renderer = CpuRenderer::new(RenderSize::new(1, 1)).expect("one-pixel target is valid");
    let mut frame = RenderFrame::new();
    for command in commands {
        frame.push(*command);
    }
    renderer
        .render(&frame)
        .expect("fixture frame is valid")
        .pixel(0, 0)
        .expect("one pixel is inside the target")
}

fn fill(pixel: Pixel) -> DrawCommand {
    DrawCommand::FillRect {
        rect: Rect::new(0.0, 0.0, 1.0, 1.0),
        color: to_color(pixel),
    }
}

#[test]
fn translucent_source_over_transparent_destination() {
    assert_eq!(
        render_one_pixel(&[
            DrawCommand::Clear(to_color(Pixel::default())),
            fill(Pixel {
                red: 200,
                green: 40,
                blue: 10,
                alpha: 128,
            }),
        ]),
        Pixel {
            red: 200,
            green: 40,
            blue: 10,
            alpha: 128,
        }
    );
}

#[test]
fn translucent_source_over_translucent_destination() {
    assert_eq!(
        render_one_pixel(&[
            DrawCommand::Clear(to_color(Pixel {
                red: 20,
                green: 100,
                blue: 240,
                alpha: 128,
            })),
            fill(Pixel {
                red: 200,
                green: 40,
                blue: 10,
                alpha: 128,
            }),
        ]),
        Pixel {
            red: 140,
            green: 60,
            blue: 86,
            alpha: 192,
        }
    );
}

#[test]
fn opaque_source_replaces_translucent_destination() {
    assert_eq!(
        render_one_pixel(&[
            DrawCommand::Clear(to_color(Pixel {
                red: 20,
                green: 100,
                blue: 240,
                alpha: 128,
            })),
            fill(Pixel {
                red: 200,
                green: 40,
                blue: 10,
                alpha: 255,
            }),
        ]),
        Pixel {
            red: 200,
            green: 40,
            blue: 10,
            alpha: 255,
        }
    );
}

#[test]
fn repeated_overlapping_translucent_fills_preserve_integer_rounding() {
    assert_eq!(
        render_one_pixel(&[
            DrawCommand::Clear(to_color(Pixel {
                red: 17,
                green: 99,
                blue: 201,
                alpha: 73,
            })),
            fill(Pixel {
                red: 220,
                green: 30,
                blue: 80,
                alpha: 96,
            }),
            fill(Pixel {
                red: 12,
                green: 210,
                blue: 150,
                alpha: 144,
            }),
        ]),
        Pixel {
            red: 55,
            green: 162,
            blue: 141,
            alpha: 206,
        }
    );
}

#[test]
fn clear_between_fills_replaces_the_previous_image() {
    assert_eq!(
        render_one_pixel(&[
            fill(Pixel {
                red: 255,
                green: 0,
                blue: 0,
                alpha: 128,
            }),
            DrawCommand::Clear(to_color(Pixel {
                red: 0,
                green: 0,
                blue: 255,
                alpha: 64,
            })),
            fill(Pixel {
                red: 0,
                green: 255,
                blue: 0,
                alpha: 128,
            }),
        ]),
        Pixel {
            red: 0,
            green: 204,
            blue: 51,
            alpha: 160,
        }
    );
}

#[test]
fn zero_alpha_output_resets_rgb_to_zero() {
    assert_eq!(
        render_one_pixel(&[
            DrawCommand::Clear(to_color(Pixel::default())),
            fill(Pixel {
                red: 255,
                green: 128,
                blue: 64,
                alpha: 0,
            }),
        ]),
        Pixel::default()
    );
}

#[test]
fn low_alpha_rounding_boundary_matches_reference() {
    assert_eq!(
        render_one_pixel(&[
            DrawCommand::Clear(to_color(Pixel {
                red: 4,
                green: 5,
                blue: 6,
                alpha: 127,
            })),
            fill(Pixel {
                red: 1,
                green: 2,
                blue: 3,
                alpha: 1,
            }),
        ]),
        Pixel {
            red: 4,
            green: 5,
            blue: 6,
            alpha: 128,
        }
    );
}

//! OpenGL ES 3 renderer for Android native windows.
//!
//! Shader compilation, drawing, and EGL presentation stay inside this
//! platform adapter. Shared rendering contracts remain platform-independent.

use katang_render::Rect;
use katang_visual::Color;

use super::egl_context::{EglContext, EglContextError};
use super::native_window::NativeWindow;
use super::{RendererLifecycle, RendererLifecycleError};

const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
const GL_NO_ERROR: u32 = 0;
const GL_VERTEX_SHADER: u32 = 0x8B31;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;
const GL_TRIANGLE_STRIP: u32 = 0x0005;
const GL_BLEND: u32 = 0x0BE2;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_ONE: u32 = 1;

const VERTEX_SHADER: &str = r#"#version 300 es
precision highp float;
uniform vec2 u_viewport;
uniform vec4 u_rect;
const vec2 CORNERS[4] = vec2[4](
    vec2(0.0, 0.0),
    vec2(1.0, 0.0),
    vec2(0.0, 1.0),
    vec2(1.0, 1.0)
);
void main() {
    vec2 point = u_rect.xy + CORNERS[gl_VertexID] * u_rect.zw;
    vec2 clip = vec2(
        (point.x / u_viewport.x) * 2.0 - 1.0,
        1.0 - (point.y / u_viewport.y) * 2.0
    );
    gl_Position = vec4(clip, 0.0, 1.0);
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 300 es
precision mediump float;
uniform vec4 u_color;
out vec4 output_color;
void main() {
    output_color = u_color;
}
"#;

#[link(name = "GLESv3")]
unsafe extern "C" {
    fn glViewport(x: i32, y: i32, width: i32, height: i32);
    fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32);
    fn glClear(mask: u32);
    fn glGetError() -> u32;
    fn glCreateShader(shader_type: u32) -> u32;
    fn glShaderSource(
        shader: u32,
        count: i32,
        source: *const *const std::ffi::c_char,
        lengths: *const i32,
    );
    fn glCompileShader(shader: u32);
    fn glGetShaderiv(shader: u32, name: u32, value: *mut i32);
    fn glDeleteShader(shader: u32);
    fn glCreateProgram() -> u32;
    fn glAttachShader(program: u32, shader: u32);
    fn glLinkProgram(program: u32);
    fn glGetProgramiv(program: u32, name: u32, value: *mut i32);
    fn glDeleteProgram(program: u32);
    fn glUseProgram(program: u32);
    fn glGetUniformLocation(program: u32, name: *const std::ffi::c_char) -> i32;
    fn glUniform2f(location: i32, first: f32, second: f32);
    fn glUniform4f(location: i32, first: f32, second: f32, third: f32, fourth: f32);
    fn glDrawArrays(mode: u32, first: i32, count: i32);
    fn glEnable(capability: u32);
    fn glBlendFuncSeparate(
        source_rgb: u32,
        destination_rgb: u32,
        source_alpha: u32,
        destination_alpha: u32,
    );
}

/// Errors returned by the Android GLES 3 renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlesRendererError {
    /// EGL display, context, or presentation failed.
    Egl(EglContextError),
    /// The target dimensions cannot be represented by GLES integer dimensions.
    DimensionsOutOfRange,
    /// A rectangle contains non-finite or negative geometry.
    InvalidGeometry,
    /// GLES could not create or compile a shader.
    ShaderCompilation,
    /// GLES could not link the rectangle program.
    ProgramLink,
    /// A required shader uniform was not found.
    UniformUnavailable,
    /// OpenGL ES reported an error after a renderer operation.
    Gl(u32),
    /// The renderer lifecycle rejected the requested operation.
    Lifecycle(RendererLifecycleError),
}

impl std::fmt::Display for GlesRendererError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Egl(error) => std::fmt::Display::fmt(error, formatter),
            Self::DimensionsOutOfRange => {
                formatter.write_str("GLES viewport dimensions are out of range")
            }
            Self::InvalidGeometry => {
                formatter.write_str("rectangle geometry must be finite and non-negative")
            }
            Self::ShaderCompilation => formatter.write_str("OpenGL ES shader compilation failed"),
            Self::ProgramLink => formatter.write_str("OpenGL ES program linking failed"),
            Self::UniformUnavailable => {
                formatter.write_str("required rectangle shader uniform is unavailable")
            }
            Self::Gl(code) => write!(formatter, "OpenGL ES error ({code:#x})"),
            Self::Lifecycle(error) => std::fmt::Display::fmt(error, formatter),
        }
    }
}

impl std::error::Error for GlesRendererError {}

impl From<EglContextError> for GlesRendererError {
    fn from(error: EglContextError) -> Self {
        Self::Egl(error)
    }
}

/// An Android GLES 3 renderer that clears, draws filled rectangles, and presents.
pub struct GlesRenderer {
    context: EglContext,
    program: u32,
    viewport_location: i32,
    rect_location: i32,
    color_location: i32,
    pub(super) lifecycle: RendererLifecycle,
}

impl GlesRenderer {
    /// Creates a GLES 3 renderer for an acquired native window.
    pub fn new(window: NativeWindow) -> Result<Self, GlesRendererError> {
        let context = EglContext::new(window)?;
        let width = i32::try_from(context.size().width)
            .map_err(|_| GlesRendererError::DimensionsOutOfRange)?;
        let height = i32::try_from(context.size().height)
            .map_err(|_| GlesRendererError::DimensionsOutOfRange)?;
        // SAFETY: EglContext has made its GLES 3 context current on this thread.
        unsafe { glViewport(0, 0, width, height) };
        check_gl()?;

        let program = create_rectangle_program()?;
        // SAFETY: the linked program is valid and the EGL context is current.
        unsafe { glUseProgram(program) };
        let viewport_location = uniform_location(program, c"u_viewport")?;
        let rect_location = uniform_location(program, c"u_rect")?;
        let color_location = uniform_location(program, c"u_color")?;
        // SAFETY: blending is configured on this renderer's current context.
        unsafe {
            glEnable(GL_BLEND);
            glBlendFuncSeparate(
                GL_SRC_ALPHA,
                GL_ONE_MINUS_SRC_ALPHA,
                GL_ONE,
                GL_ONE_MINUS_SRC_ALPHA,
            );
        }
        check_gl()?;

        let mut lifecycle = RendererLifecycle::new();
        lifecycle
            .attach(context.size())
            .map_err(GlesRendererError::Lifecycle)?;

        Ok(Self {
            context,
            program,
            viewport_location,
            rect_location,
            color_location,
            lifecycle,
        })
    }

    /// Returns the current physical-pixel render size.
    #[must_use]
    pub const fn size(&self) -> katang_render::RenderSize {
        self.context.size()
    }

    /// Suspends complete-frame submissions while retaining the EGL surface.
    pub fn suspend(&mut self) -> Result<(), GlesRendererError> {
        self.lifecycle
            .suspend()
            .map_err(GlesRendererError::Lifecycle)
    }

    /// Resumes complete-frame submissions after suspension.
    pub fn resume(&mut self) -> Result<(), GlesRendererError> {
        self.lifecycle
            .resume()
            .map_err(GlesRendererError::Lifecycle)
    }

    /// Reattaches the renderer to a replacement Android native window.
    ///
    /// The EGL display and GLES context are retained. A new window surface is
    /// created and made current before the previous surface is destroyed.
    /// Call this from the host's native-window-created/recreated lifecycle event.
    pub fn replace_window(&mut self, window: NativeWindow) -> Result<(), GlesRendererError> {
        if self.lifecycle.in_flight().is_some() {
            return Err(GlesRendererError::Lifecycle(
                RendererLifecycleError::SubmissionInFlight,
            ));
        }
        let size = self.context.replace_window(window)?;
        self.lifecycle
            .recreate_surface(size)
            .map_err(GlesRendererError::Lifecycle)?;
        let width =
            i32::try_from(size.width).map_err(|_| GlesRendererError::DimensionsOutOfRange)?;
        let height =
            i32::try_from(size.height).map_err(|_| GlesRendererError::DimensionsOutOfRange)?;
        // SAFETY: the retained GLES context is current on the render thread
        // with the replacement window surface bound.
        unsafe { glViewport(0, 0, width, height) };
        check_gl()?;
        Ok(())
    }

    /// Refreshes the viewport from the current native-window pixel dimensions.
    pub fn resize(&mut self) -> Result<(), GlesRendererError> {
        let size = self.context.refresh_size()?;
        self.lifecycle
            .resize(size)
            .map_err(GlesRendererError::Lifecycle)?;
        let width =
            i32::try_from(size.width).map_err(|_| GlesRendererError::DimensionsOutOfRange)?;
        let height =
            i32::try_from(size.height).map_err(|_| GlesRendererError::DimensionsOutOfRange)?;
        // SAFETY: the owned EGL context remains current on this render thread.
        unsafe { glViewport(0, 0, width, height) };
        check_gl()?;
        Ok(())
    }

    /// Clears the complete surface. Call `present` once after all frame commands.
    pub fn clear(&mut self, color: Color) -> Result<(), GlesRendererError> {
        // SAFETY: the owned EGL context remains current on this render thread.
        unsafe {
            glClearColor(
                color.red as f32,
                color.green as f32,
                color.blue as f32,
                color.alpha as f32,
            );
            glClear(GL_COLOR_BUFFER_BIT);
        }
        check_gl()?;
        Ok(())
    }

    /// Draws a filled rectangle in top-left-origin physical-pixel coordinates.
    ///
    /// The rectangle is clipped by the GLES viewport. Zero-area rectangles
    /// are no-ops. Input colors use normalized straight-alpha RGBA channels.
    pub fn fill_rect(&mut self, rect: Rect, color: Color) -> Result<(), GlesRendererError> {
        if !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
            || rect.width < 0.0
            || rect.height < 0.0
            || !(rect.x + rect.width).is_finite()
            || !(rect.y + rect.height).is_finite()
        {
            return Err(GlesRendererError::InvalidGeometry);
        }
        if rect.width == 0.0 || rect.height == 0.0 {
            return Ok(());
        }

        let size = self.context.size();
        // SAFETY: the linked program and its uniforms belong to the current context.
        unsafe {
            glUseProgram(self.program);
            glUniform2f(
                self.viewport_location,
                size.width as f32,
                size.height as f32,
            );
            glUniform4f(
                self.rect_location,
                rect.x as f32,
                rect.y as f32,
                rect.width as f32,
                rect.height as f32,
            );
            glUniform4f(
                self.color_location,
                color.red as f32,
                color.green as f32,
                color.blue as f32,
                color.alpha as f32,
            );
            glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        }
        check_gl()?;
        Ok(())
    }

    /// Presents all commands issued since the previous buffer swap.
    pub fn present(&mut self) -> Result<(), GlesRendererError> {
        check_gl()?;
        self.context.swap_buffers()?;
        Ok(())
    }
}

impl Drop for GlesRenderer {
    fn drop(&mut self) {
        // SAFETY: the program belongs to this still-live, current EGL context.
        unsafe { glDeleteProgram(self.program) };
    }
}

fn create_rectangle_program() -> Result<u32, GlesRendererError> {
    let vertex = compile_shader(GL_VERTEX_SHADER, VERTEX_SHADER)?;
    let fragment = match compile_shader(GL_FRAGMENT_SHADER, FRAGMENT_SHADER) {
        Ok(shader) => shader,
        Err(error) => {
            // SAFETY: vertex is a successfully created shader owned here.
            unsafe { glDeleteShader(vertex) };
            return Err(error);
        }
    };
    // SAFETY: the EGL context is current and both shader handles are live.
    let program = unsafe { glCreateProgram() };
    if program == 0 {
        // SAFETY: both shader handles are owned by this function.
        unsafe {
            glDeleteShader(vertex);
            glDeleteShader(fragment);
        }
        return Err(GlesRendererError::ProgramLink);
    }
    // SAFETY: all handles are valid and belong to the current context.
    unsafe {
        glAttachShader(program, vertex);
        glAttachShader(program, fragment);
        glLinkProgram(program);
        glDeleteShader(vertex);
        glDeleteShader(fragment);
    }
    let mut linked = 0;
    // SAFETY: program is a live handle and linked is a writable output.
    unsafe { glGetProgramiv(program, GL_LINK_STATUS, &mut linked) };
    if linked == 0 {
        // SAFETY: program was created by this function and is not retained.
        unsafe { glDeleteProgram(program) };
        return Err(GlesRendererError::ProgramLink);
    }
    check_gl()?;
    Ok(program)
}

fn compile_shader(kind: u32, source: &str) -> Result<u32, GlesRendererError> {
    // SAFETY: the EGL context is current.
    let shader = unsafe { glCreateShader(kind) };
    if shader == 0 {
        return Err(GlesRendererError::ShaderCompilation);
    }
    let source =
        std::ffi::CString::new(source).map_err(|_| GlesRendererError::ShaderCompilation)?;
    let pointer = source.as_ptr();
    // SAFETY: pointer remains valid for the duration of glShaderSource.
    unsafe {
        glShaderSource(shader, 1, &pointer, std::ptr::null());
        glCompileShader(shader);
    }
    let mut compiled = 0;
    // SAFETY: shader is live and compiled is a writable output.
    unsafe { glGetShaderiv(shader, GL_COMPILE_STATUS, &mut compiled) };
    if compiled == 0 {
        // SAFETY: shader was created by this function.
        unsafe { glDeleteShader(shader) };
        return Err(GlesRendererError::ShaderCompilation);
    }
    check_gl()?;
    Ok(shader)
}

fn uniform_location(program: u32, name: &std::ffi::CStr) -> Result<i32, GlesRendererError> {
    // SAFETY: program is linked and name is a null-terminated static C string.
    let location = unsafe { glGetUniformLocation(program, name.as_ptr()) };
    if location < 0 {
        Err(GlesRendererError::UniformUnavailable)
    } else {
        Ok(location)
    }
}

fn check_gl() -> Result<(), GlesRendererError> {
    // SAFETY: a GLES 3 context is current on the calling render thread.
    let error = unsafe { glGetError() };
    if error == GL_NO_ERROR {
        Ok(())
    } else {
        Err(GlesRendererError::Gl(error))
    }
}

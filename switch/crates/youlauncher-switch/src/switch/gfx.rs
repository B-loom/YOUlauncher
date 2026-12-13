//! EGL on libnx's default window, OpenGL ES 3 through switch-mesa (nouveau), drawn with glow:
//! the same GL stack wgpu's GLES backend uses, which is how the Horizon renderer will reach it.

use std::ffi::CString;
use std::ptr;

use glow::HasContext;
use nx_sys as nx;
use nx_sys::egl::*;

use super::Scene;

pub struct Gfx {
    display: EGLDisplay,
    surface: EGLSurface,
    context: EGLContext,
    gl: glow::Context,
    pub width: u32,
    pub height: u32,
    pub gl_version: String,
}

impl Gfx {
    /// `width`x`height` is the framebuffer: 1280x720 handheld, 1920x1080 docked.
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        unsafe {
            let display = eglGetDisplay(EGL_DEFAULT_DISPLAY);
            if display.is_null() {
                return Err(format!("eglGetDisplay failed ({:#x})", eglGetError()));
            }
            let (mut major, mut minor) = (0, 0);
            if eglInitialize(display, &mut major, &mut minor) == EGL_FALSE {
                return Err(format!("eglInitialize failed ({:#x})", eglGetError()));
            }
            if eglBindAPI(EGL_OPENGL_ES_API) == EGL_FALSE {
                return Err(format!("eglBindAPI failed ({:#x})", eglGetError()));
            }
            let config_attribs = [
                EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
                EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
                EGL_RED_SIZE, 8,
                EGL_GREEN_SIZE, 8,
                EGL_BLUE_SIZE, 8,
                EGL_ALPHA_SIZE, 8,
                EGL_DEPTH_SIZE, 24,
                EGL_STENCIL_SIZE, 8,
                EGL_NONE,
            ];
            let mut config = ptr::null_mut();
            let mut n = 0;
            if eglChooseConfig(display, config_attribs.as_ptr(), &mut config, 1, &mut n) == EGL_FALSE || n == 0 {
                return Err(format!("no EGL config ({:#x})", eglGetError()));
            }
            let window = nx::nwindowGetDefault();
            // Without this the surface reports 0x0 until the first frame. Back from the game, the
            // window may keep the game's size: the frame is then that size (`width`, `height`).
            let rc = nx::nwindowSetDimensions(window, width, height);
            if rc != 0 {
                crate::log!("gfx: nwindowSetDimensions({width}x{height}) failed ({rc:#x}), the window's own size");
            }
            let surface = eglCreateWindowSurface(display, config, window.cast(), ptr::null());
            if surface.is_null() {
                return Err(format!("eglCreateWindowSurface failed ({:#x})", eglGetError()));
            }
            let context_attribs = [EGL_CONTEXT_MAJOR_VERSION, 3, EGL_CONTEXT_MINOR_VERSION, 2, EGL_NONE];
            let context = eglCreateContext(display, config, EGL_NO_CONTEXT, context_attribs.as_ptr());
            if context.is_null() {
                return Err(format!("eglCreateContext (GLES 3.2) failed ({:#x})", eglGetError()));
            }
            if eglMakeCurrent(display, surface, surface, context) == EGL_FALSE {
                return Err(format!("eglMakeCurrent failed ({:#x})", eglGetError()));
            }
            eglSwapInterval(display, 1);
            let gl = glow::Context::from_loader_function(|name| {
                let name = CString::new(name).unwrap();
                eglGetProcAddress(name.as_ptr())
            });
            let (mut w, mut h) = (0u32, 0u32);
            nx::nwindowGetDimensions(window, &mut w, &mut h);
            let gl_version = format!(
                "EGL {major}.{minor}, {} on {}",
                gl.get_parameter_string(glow::VERSION),
                gl.get_parameter_string(glow::RENDERER)
            );
            Ok(Self { display, surface, context, gl, width: w, height: h, gl_version })
        }
    }

    /// A GL function of this context, for another GL binding (the launcher's egui_glow).
    pub fn proc_address(&self, name: &str) -> *const std::ffi::c_void {
        let name = CString::new(name).unwrap_or_default();
        unsafe { eglGetProcAddress(name.as_ptr()) as *const std::ffi::c_void }
    }

    /// Clears the whole frame to an opaque colour.
    pub fn clear(&self, r: u8, g: u8, b: u8) {
        unsafe {
            self.gl.viewport(0, 0, self.width as i32, self.height as i32);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.clear_color(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
    }

    /// Shows the frame drawn (at the screen's refresh: swap interval 1).
    pub fn swap(&self) {
        unsafe { eglSwapBuffers(self.display, self.surface) };
    }

    pub fn draw(&self, scene: &Scene) {
        let gl = &self.gl;
        unsafe {
            gl.viewport(0, 0, self.width as i32, self.height as i32);
            gl.disable(glow::SCISSOR_TEST);
            let [r, g, b] = scene.background;
            gl.clear_color(r, g, b, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            // A scissored clear draws the square without a shader.
            let size = Scene::SIZE as i32;
            let x = scene.x as i32 - size / 2;
            let y = self.height as i32 - (scene.y as i32 + size / 2);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(x, y, size, size);
            let [r, g, b] = scene.color;
            gl.clear_color(r, g, b, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            eglSwapBuffers(self.display, self.surface);
        }
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        unsafe {
            eglMakeCurrent(self.display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
            eglDestroyContext(self.display, self.context);
            eglDestroySurface(self.display, self.surface);
            // The game may already use the same display (it set up its device while this drew):
            // terminating it would take the game's context with it.
            eglReleaseThread();
        }
    }
}

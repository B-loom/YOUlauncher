//! OpenGL renderer (through eframe's glow context): chunk meshes, sky/fog, block outline.
//! All GL calls happen inside egui's paint callback, on the render thread.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use eframe::glow::{self, HasContext};

use crate::atlas::{self, Atlas};
use crate::mesh::{ChunkMesh, FLOATS};

struct Gpu {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    count: i32,
}

struct ChunkGpu {
    solid: Option<Gpu>,
    translucent: Option<Gpu>,
}

pub struct Frame {
    pub mvp: [f32; 16],
    pub cam: [f32; 3],
    pub sky: [f32; 3],
    pub fog: (f32, f32),
    pub outline: Option<[i32; 3]>,
    pub underwater: bool,
}

pub struct Renderer {
    prog: Option<Prog>,
    atlas_rgba: Option<Vec<u8>>,
    tex: Option<glow::Texture>,
    chunks: HashMap<(i32, i32), ChunkGpu>,
    pub pending: Vec<((i32, i32), Option<ChunkMesh>)>,
    lines: Option<Gpu>,
    pub frame: Option<Frame>,
    pub error: Option<String>,
}

struct Prog {
    p: glow::Program,
    mvp: Option<glow::UniformLocation>,
    cam: Option<glow::UniformLocation>,
    tex: Option<glow::UniformLocation>,
    fog: Option<glow::UniformLocation>,
    fog_range: Option<glow::UniformLocation>,
    cut: Option<glow::UniformLocation>,
}

const VS: &str = r#"
IN vec3 a_pos;
IN vec2 a_uv;
IN vec3 a_col;
uniform mat4 u_mvp;
uniform vec3 u_cam;
OUT vec2 v_uv;
OUT vec3 v_col;
OUT float v_dist;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
    v_uv = a_uv;
    v_col = a_col;
    v_dist = length(a_pos.xz - u_cam.xz);
}
"#;

const FS: &str = r#"
IN vec2 v_uv;
IN vec3 v_col;
IN float v_dist;
uniform sampler2D u_tex;
uniform vec3 u_fog;
uniform vec2 u_fog_range;
uniform float u_cut;
FRAG_OUT
void main() {
    vec4 t = TEX(u_tex, v_uv);
    if (t.a < u_cut) discard;
    float f = clamp((v_dist - u_fog_range.x) / (u_fog_range.y - u_fog_range.x), 0.0, 1.0);
    FRAG_COLOR = vec4(mix(t.rgb * v_col, u_fog, f), t.a);
}
"#;

impl Renderer {
    pub fn new(atlas: &Atlas) -> Arc<Mutex<Renderer>> {
        Arc::new(Mutex::new(Renderer {
            prog: None,
            atlas_rgba: Some(atlas.rgba.clone()),
            tex: None,
            chunks: HashMap::new(),
            pending: Vec::new(),
            lines: None,
            frame: None,
            error: None,
        }))
    }

    unsafe fn init(&mut self, gl: &glow::Context) -> Result<(), String> {
        let ver = eframe::egui_glow::ShaderVersion::get(gl);
        let new = ver.is_new_shader_interface();
        let head = ver.version_declaration();
        let vs = format!("{head}\n{}", VS.replace("IN ", if new { "in " } else { "attribute " }).replace("OUT ", if new { "out " } else { "varying " }));
        let fs = format!(
            "{head}\nprecision mediump float;\n{}",
            FS.replace("IN ", if new { "in " } else { "varying " })
                .replace("FRAG_OUT", if new { "out vec4 o_color;" } else { "" })
                .replace("FRAG_COLOR", if new { "o_color" } else { "gl_FragColor" })
                .replace("TEX(", if new { "texture(" } else { "texture2D(" })
        );
        let fs = if head.contains("es") { fs } else { fs.replace("precision mediump float;\n", "") };
        let p = gl.create_program()?;
        let mut shaders = Vec::new();
        for (kind, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, &src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(format!("Shader : {}", gl.get_shader_info_log(s)));
            }
            gl.attach_shader(p, s);
            shaders.push(s);
        }
        gl.bind_attrib_location(p, 0, "a_pos");
        gl.bind_attrib_location(p, 1, "a_uv");
        gl.bind_attrib_location(p, 2, "a_col");
        gl.link_program(p);
        if !gl.get_program_link_status(p) {
            return Err(format!("Programme : {}", gl.get_program_info_log(p)));
        }
        for s in shaders {
            gl.detach_shader(p, s);
            gl.delete_shader(s);
        }
        self.prog = Some(Prog {
            mvp: gl.get_uniform_location(p, "u_mvp"),
            cam: gl.get_uniform_location(p, "u_cam"),
            tex: gl.get_uniform_location(p, "u_tex"),
            fog: gl.get_uniform_location(p, "u_fog"),
            fog_range: gl.get_uniform_location(p, "u_fog_range"),
            cut: gl.get_uniform_location(p, "u_cut"),
            p,
        });
        let tex = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        let rgba = self.atlas_rgba.take().unwrap_or_default();
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            atlas::SIZE as i32,
            atlas::SIZE as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&rgba)),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        self.tex = Some(tex);
        Ok(())
    }

    unsafe fn upload(gl: &glow::Context, data: &[f32]) -> Option<Gpu> {
        if data.is_empty() {
            return None;
        }
        let vao = gl.create_vertex_array().ok()?;
        let vbo = gl.create_buffer().ok()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, std::mem::size_of_val(data));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
        let stride = (FLOATS * 4) as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 12);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 3, glow::FLOAT, false, stride, 20);
        gl.bind_vertex_array(None);
        Some(Gpu { vao, vbo, count: (data.len() / FLOATS) as i32 })
    }

    unsafe fn free(gl: &glow::Context, g: Option<Gpu>) {
        if let Some(g) = g {
            gl.delete_vertex_array(g.vao);
            gl.delete_buffer(g.vbo);
        }
    }

    pub fn paint(&mut self, gl: &glow::Context) {
        unsafe {
            if self.prog.is_none() && self.error.is_none() {
                if let Err(e) = self.init(gl) {
                    self.error = Some(e);
                }
            }
            let Some(frame) = self.frame.take() else { return };
            // Uploads (and deletions) queued by the game.
            for (key, mesh) in std::mem::take(&mut self.pending) {
                if let Some(old) = self.chunks.remove(&key) {
                    Self::free(gl, old.solid);
                    Self::free(gl, old.translucent);
                }
                if let Some(m) = mesh {
                    let g = ChunkGpu { solid: Self::upload(gl, &m.solid), translucent: Self::upload(gl, &m.translucent) };
                    self.chunks.insert(key, g);
                }
            }
            gl.clear_color(frame.sky[0], frame.sky[1], frame.sky[2], 1.0);
            gl.depth_mask(true);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            let Some(prog) = &self.prog else { return };
            gl.use_program(Some(prog.p));
            gl.uniform_matrix_4_f32_slice(prog.mvp.as_ref(), false, &frame.mvp);
            gl.uniform_3_f32(prog.cam.as_ref(), frame.cam[0], frame.cam[1], frame.cam[2]);
            gl.uniform_3_f32(prog.fog.as_ref(), frame.sky[0], frame.sky[1], frame.sky[2]);
            gl.uniform_2_f32(prog.fog_range.as_ref(), frame.fog.0, frame.fog.1);
            gl.uniform_1_i32(prog.tex.as_ref(), 0);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, self.tex);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.front_face(glow::CCW);
            gl.disable(glow::BLEND);
            gl.uniform_1_f32(prog.cut.as_ref(), 0.5);
            for c in self.chunks.values() {
                if let Some(g) = &c.solid {
                    gl.bind_vertex_array(Some(g.vao));
                    gl.draw_arrays(glow::TRIANGLES, 0, g.count);
                }
            }
            // Outline of the targeted block.
            if let Some(b) = frame.outline {
                let data = outline(b);
                if let Some(old) = self.lines.take() {
                    Self::free(gl, Some(old));
                }
                self.lines = Self::upload(gl, &data);
                if let Some(l) = &self.lines {
                    gl.uniform_1_f32(prog.cut.as_ref(), 0.0);
                    gl.bind_vertex_array(Some(l.vao));
                    gl.draw_arrays(glow::LINES, 0, l.count);
                }
            }
            // Water, ice, stained glass: blended, far to near.
            gl.uniform_1_f32(prog.cut.as_ref(), 0.01);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            let mut order: Vec<(&(i32, i32), &ChunkGpu)> = self.chunks.iter().filter(|(_, c)| c.translucent.is_some()).collect();
            let d = |k: &(i32, i32)| {
                let (x, z) = (k.0 as f32 * 16.0 + 8.0 - frame.cam[0], k.1 as f32 * 16.0 + 8.0 - frame.cam[2]);
                x * x + z * z
            };
            order.sort_by(|a, b| d(b.0).total_cmp(&d(a.0)));
            for (_, c) in order {
                if let Some(g) = &c.translucent {
                    gl.bind_vertex_array(Some(g.vao));
                    gl.draw_arrays(glow::TRIANGLES, 0, g.count);
                }
            }
            gl.depth_mask(true);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            let _ = frame.underwater;
        }
    }
}

fn outline(b: [i32; 3]) -> Vec<f32> {
    let (x, y, z) = (b[0] as f32 - 0.002, b[1] as f32 - 0.002, b[2] as f32 - 0.002);
    let s = 1.004;
    let uv = Atlas::uv(1);
    let p = |dx: f32, dy: f32, dz: f32| [x + dx * s, y + dy * s, z + dz * s];
    let edges = [
        (p(0., 0., 0.), p(1., 0., 0.)),
        (p(1., 0., 0.), p(1., 0., 1.)),
        (p(1., 0., 1.), p(0., 0., 1.)),
        (p(0., 0., 1.), p(0., 0., 0.)),
        (p(0., 1., 0.), p(1., 1., 0.)),
        (p(1., 1., 0.), p(1., 1., 1.)),
        (p(1., 1., 1.), p(0., 1., 1.)),
        (p(0., 1., 1.), p(0., 1., 0.)),
        (p(0., 0., 0.), p(0., 1., 0.)),
        (p(1., 0., 0.), p(1., 1., 0.)),
        (p(1., 0., 1.), p(1., 1., 1.)),
        (p(0., 0., 1.), p(0., 1., 1.)),
    ];
    let mut v = Vec::new();
    for (a, b) in edges {
        for q in [a, b] {
            v.extend_from_slice(&[q[0], q[1], q[2], uv[0], uv[1], 0.0, 0.0, 0.0]);
        }
    }
    v
}

pub fn mat_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut r = [0.0; 16];
    for c in 0..4 {
        for row in 0..4 {
            r[c * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[c * 4 + k]).sum();
        }
    }
    r
}

pub fn perspective(fovy_deg: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / (fovy_deg.to_radians() / 2.0).tan();
    let mut m = [0.0; 16];
    m[0] = f / aspect;
    m[5] = f;
    m[10] = (far + near) / (near - far);
    m[11] = -1.0;
    m[14] = 2.0 * far * near / (near - far);
    m
}

pub fn look(eye: [f32; 3], f: [f32; 3]) -> [f32; 16] {
    let n = |v: [f32; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
        [v[0] / l, v[1] / l, v[2] / l]
    };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let f = n(f);
    let r = n(cross(f, [0.0, 1.0, 0.0]));
    let u = cross(r, f);
    [r[0], u[0], -f[0], 0.0, r[1], u[1], -f[1], 0.0, r[2], u[2], -f[2], 0.0, -dot(r, eye), -dot(u, eye), dot(f, eye), 1.0]
}

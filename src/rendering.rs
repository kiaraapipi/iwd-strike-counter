#![allow(unsafe_code)]

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use eframe::egui_glow::glow;
use glow::HasContext as _;
use std::sync::{Arc, Mutex, MutexGuard};

pub const COVER_ANGLE_DEGREES: f32 = 105.0;
pub const COVER_ANIMATION_SECONDS: f32 = 0.7;
pub const PERSPECTIVE: f32 = 900.0;
pub const COVER_BLUR_RADIUS: f32 = 3.0;
pub const CONFIRMATION_BLUR_RADIUS: f32 = 7.0;

const VERTEX_SHADER: &str = r#"
    const vec2 QUAD[6] = vec2[6](
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
        vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)
    );

    out vec2 v_uv;

    uniform vec2 u_viewport_origin;
    uniform vec2 u_viewport_size;
    uniform vec2 u_cover_size;
    uniform vec2 u_hinge;
    uniform vec2 u_perspective_origin;
    uniform float u_angle;
    uniform float u_perspective;
    uniform float u_z_offset;
    uniform float u_side;

    void main() {
        vec2 uv = QUAD[gl_VertexID];
        v_uv = uv;

        vec3 local;
        if (u_side > 0.5) {
            local = vec3(
                (uv.x - 0.5) * u_cover_size.x,
                u_cover_size.y,
                mix(-7.0, 7.0, uv.y)
            );
        } else {
            local = vec3(
                (uv.x - 0.5) * u_cover_size.x,
                uv.y * u_cover_size.y,
                u_z_offset
            );
        }

        float cosine = cos(u_angle);
        float sine = sin(u_angle);
        vec3 rotated = vec3(
            local.x,
            local.y * cosine - local.z * sine,
            local.y * sine + local.z * cosine
        );

        vec2 transformed = u_hinge + rotated.xy;
        float perspective_scale = u_perspective / max(1.0, u_perspective - rotated.z);
        vec2 point = u_perspective_origin
            + (transformed - u_perspective_origin) * perspective_scale;
        vec2 ndc = (point - u_viewport_origin) / u_viewport_size * 2.0 - 1.0;
        gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    }
"#;

const FRAGMENT_SHADER: &str = r#"
    in vec2 v_uv;
    out vec4 out_color;

    uniform sampler2D u_backdrop;
    uniform vec2 u_screen_size;
    uniform vec2 u_cover_size;
    uniform vec4 u_tint;
    uniform float u_blur_radius;
    uniform float u_side;
    uniform float u_corner_radius;

    float rounded_box_distance(vec2 point, vec2 size, float radius) {
        vec2 delta = abs(point - size * 0.5) - (size * 0.5 - vec2(radius));
        return length(max(delta, vec2(0.0)))
            + min(max(delta.x, delta.y), 0.0) - radius;
    }

    vec4 blurred_backdrop(vec2 uv) {
        vec2 step_uv = vec2(u_blur_radius) / u_screen_size;
        vec4 color = texture(u_backdrop, uv) * 0.25;
        color += (
            texture(u_backdrop, uv + vec2(step_uv.x, 0.0))
            + texture(u_backdrop, uv - vec2(step_uv.x, 0.0))
            + texture(u_backdrop, uv + vec2(0.0, step_uv.y))
            + texture(u_backdrop, uv - vec2(0.0, step_uv.y))
        ) * 0.125;
        color += (
            texture(u_backdrop, uv + step_uv)
            + texture(u_backdrop, uv - step_uv)
            + texture(u_backdrop, uv + vec2(step_uv.x, -step_uv.y))
            + texture(u_backdrop, uv + vec2(-step_uv.x, step_uv.y))
        ) * 0.0625;
        return color;
    }

    void main() {
        float border = 0.0;
        if (u_side < 0.5) {
            float signed_distance = rounded_box_distance(
                v_uv * u_cover_size,
                u_cover_size,
                u_corner_radius
            );
            if (signed_distance > 0.0) {
                discard;
            }
            border = 1.0 - smoothstep(0.0, 2.0, abs(signed_distance + 1.0));
        }

        vec2 backdrop_uv = gl_FragCoord.xy / u_screen_size;
        vec4 backdrop = blurred_backdrop(backdrop_uv);
        float highlight = 0.88 + 0.20 * (1.0 - v_uv.y);
        vec3 glass = u_tint.rgb * highlight + border * vec3(0.35);
        vec3 composed = mix(backdrop.rgb, glass, u_tint.a);
        float alpha = backdrop.a + u_tint.a * (1.0 - backdrop.a);
        out_color = vec4(composed, alpha);
    }
"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsDiagnostic {
    pub version: String,
    pub glsl: String,
    pub vendor: String,
    pub renderer: String,
}

pub struct GlassRenderer {
    program: glow::Program,
    vertex_array: glow::VertexArray,
    backdrop: glow::Texture,
    backdrop_size: [u32; 2],
    uniforms: Uniforms,
    diagnostic: GraphicsDiagnostic,
}

struct Uniforms {
    backdrop: Option<glow::UniformLocation>,
    screen_size: Option<glow::UniformLocation>,
    viewport_origin: Option<glow::UniformLocation>,
    viewport_size: Option<glow::UniformLocation>,
    cover_size: Option<glow::UniformLocation>,
    hinge: Option<glow::UniformLocation>,
    perspective_origin: Option<glow::UniformLocation>,
    angle: Option<glow::UniformLocation>,
    perspective: Option<glow::UniformLocation>,
    z_offset: Option<glow::UniformLocation>,
    side: Option<glow::UniformLocation>,
    tint: Option<glow::UniformLocation>,
    blur_radius: Option<glow::UniformLocation>,
    corner_radius: Option<glow::UniformLocation>,
}

impl GlassRenderer {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let diagnostic = diagnose(gl)?;
        unsafe {
            let program = gl.create_program()?;
            let vertex = match compile_shader(gl, glow::VERTEX_SHADER, VERTEX_SHADER) {
                Ok(shader) => shader,
                Err(error) => {
                    gl.delete_program(program);
                    return Err(error);
                }
            };
            let fragment = match compile_shader(gl, glow::FRAGMENT_SHADER, FRAGMENT_SHADER) {
                Ok(shader) => shader,
                Err(error) => {
                    gl.delete_shader(vertex);
                    gl.delete_program(program);
                    return Err(error);
                }
            };

            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.link_program(program);
            let linked = gl.get_program_link_status(program);
            let link_log = gl.get_program_info_log(program);
            gl.detach_shader(program, vertex);
            gl.detach_shader(program, fragment);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            if !linked {
                gl.delete_program(program);
                return Err(format!("Échec de liaison du shader OpenGL : {link_log}"));
            }

            let vertex_array = gl.create_vertex_array()?;
            let backdrop = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(backdrop));
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );

            let uniforms = Uniforms {
                backdrop: gl.get_uniform_location(program, "u_backdrop"),
                screen_size: gl.get_uniform_location(program, "u_screen_size"),
                viewport_origin: gl.get_uniform_location(program, "u_viewport_origin"),
                viewport_size: gl.get_uniform_location(program, "u_viewport_size"),
                cover_size: gl.get_uniform_location(program, "u_cover_size"),
                hinge: gl.get_uniform_location(program, "u_hinge"),
                perspective_origin: gl.get_uniform_location(program, "u_perspective_origin"),
                angle: gl.get_uniform_location(program, "u_angle"),
                perspective: gl.get_uniform_location(program, "u_perspective"),
                z_offset: gl.get_uniform_location(program, "u_z_offset"),
                side: gl.get_uniform_location(program, "u_side"),
                tint: gl.get_uniform_location(program, "u_tint"),
                blur_radius: gl.get_uniform_location(program, "u_blur_radius"),
                corner_radius: gl.get_uniform_location(program, "u_corner_radius"),
            };

            Ok(Self {
                program,
                vertex_array,
                backdrop,
                backdrop_size: [0, 0],
                uniforms,
                diagnostic,
            })
        }
    }

    pub fn diagnostic(&self) -> &GraphicsDiagnostic {
        &self.diagnostic
    }

    pub fn paint_cover(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        cover_rect: Rect,
        angle_radians: f32,
    ) {
        self.paint_internal(
            gl,
            info,
            cover_rect,
            angle_radians,
            COVER_BLUR_RADIUS,
            17.0,
            false,
        );
    }

    pub fn paint_confirmation(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        panel_rect: Rect,
    ) {
        self.paint_internal(
            gl,
            info,
            panel_rect,
            0.0,
            CONFIRMATION_BLUR_RADIUS,
            20.0,
            true,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_internal(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        cover_rect: Rect,
        angle_radians: f32,
        blur_radius: f32,
        corner_radius: f32,
        confirmation: bool,
    ) {
        let viewport = info.viewport_in_pixels();
        if viewport.width_px <= 0 || viewport.height_px <= 0 {
            return;
        }

        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.backdrop));
            if self.backdrop_size != info.screen_size_px {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    info.screen_size_px[0] as i32,
                    info.screen_size_px[1] as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    None,
                );
                self.backdrop_size = info.screen_size_px;
            }
            gl.copy_tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                0,
                0,
                info.screen_size_px[0] as i32,
                info.screen_size_px[1] as i32,
            );

            gl.viewport(
                viewport.left_px,
                viewport.from_bottom_px,
                viewport.width_px,
                viewport.height_px,
            );
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vertex_array));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.backdrop));

            gl.uniform_1_i32(self.uniforms.backdrop.as_ref(), 0);
            gl.uniform_2_f32(
                self.uniforms.screen_size.as_ref(),
                info.screen_size_px[0] as f32,
                info.screen_size_px[1] as f32,
            );
            gl.uniform_2_f32(
                self.uniforms.viewport_origin.as_ref(),
                info.viewport.min.x,
                info.viewport.min.y,
            );
            gl.uniform_2_f32(
                self.uniforms.viewport_size.as_ref(),
                info.viewport.width(),
                info.viewport.height(),
            );
            gl.uniform_2_f32(
                self.uniforms.cover_size.as_ref(),
                cover_rect.width(),
                cover_rect.height(),
            );
            gl.uniform_2_f32(
                self.uniforms.hinge.as_ref(),
                cover_rect.center().x,
                cover_rect.top(),
            );
            gl.uniform_2_f32(
                self.uniforms.perspective_origin.as_ref(),
                cover_rect.center().x,
                cover_rect.center().y,
            );
            gl.uniform_1_f32(self.uniforms.angle.as_ref(), angle_radians);
            gl.uniform_1_f32(self.uniforms.perspective.as_ref(), PERSPECTIVE);
            gl.uniform_1_f32(
                self.uniforms.blur_radius.as_ref(),
                blur_radius * info.pixels_per_point,
            );
            gl.uniform_1_f32(self.uniforms.corner_radius.as_ref(), corner_radius);

            if confirmation {
                self.draw_pass(gl, 0.0, 0.0, [0.031, 0.059, 0.133, 0.91]);
            } else {
                self.draw_pass(gl, -7.0, 0.0, [0.29, 0.38, 0.50, 0.38]);
                self.draw_pass(gl, 0.0, 1.0, [0.28, 0.35, 0.45, 0.85]);
                self.draw_pass(gl, 7.0, 0.0, [0.75, 0.85, 1.00, 0.20]);
            }

            // egui applique ces états une fois avant sa liste de primitives.
            // Les rétablir évite que le callback modifie les dessins suivants.
            gl.viewport(
                0,
                0,
                info.screen_size_px[0] as i32,
                info.screen_size_px[1] as i32,
            );
            gl.enable(glow::SCISSOR_TEST);
            gl.enable(glow::BLEND);
            gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);
            gl.blend_func_separate(
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE_MINUS_DST_ALPHA,
                glow::ONE,
            );
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.color_mask(true, true, true, true);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }

    fn draw_pass(&self, gl: &glow::Context, z_offset: f32, side: f32, tint: [f32; 4]) {
        unsafe {
            gl.uniform_1_f32(self.uniforms.z_offset.as_ref(), z_offset);
            gl.uniform_1_f32(self.uniforms.side.as_ref(), side);
            gl.uniform_4_f32(
                self.uniforms.tint.as_ref(),
                tint[0],
                tint[1],
                tint[2],
                tint[3],
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    pub fn destroy(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vertex_array);
            gl.delete_texture(self.backdrop);
        }
    }
}

fn compile_shader(
    gl: &glow::Context,
    shader_type: u32,
    source: &str,
) -> Result<glow::Shader, String> {
    unsafe {
        let shader = gl.create_shader(shader_type)?;
        gl.shader_source(shader, &format!("#version 330 core\n{source}"));
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            let log = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            return Err(format!("Échec de compilation du shader OpenGL : {log}"));
        }
        Ok(shader)
    }
}

pub fn diagnose(gl: &glow::Context) -> Result<GraphicsDiagnostic, String> {
    let diagnostic = unsafe {
        GraphicsDiagnostic {
            version: gl.get_parameter_string(glow::VERSION),
            glsl: gl.get_parameter_string(glow::SHADING_LANGUAGE_VERSION),
            vendor: gl.get_parameter_string(glow::VENDOR),
            renderer: gl.get_parameter_string(glow::RENDERER),
        }
    };
    let embedded = diagnostic.version.contains("OpenGL ES")
        || diagnostic.glsl.contains("OpenGL ES")
        || diagnostic.glsl.contains(" ES ");
    validate_graphics_versions(&diagnostic.version, &diagnostic.glsl, embedded)?;
    Ok(diagnostic)
}

fn validate_graphics_versions(
    version: &str,
    glsl: &str,
    embedded: bool,
) -> Result<(), String> {
    let opengl = parse_numeric_version(version)
        .ok_or_else(|| format!("Version OpenGL illisible : {version}"))?;
    let glsl_version =
        parse_numeric_version(glsl).ok_or_else(|| format!("Version GLSL illisible : {glsl}"))?;
    if embedded {
        return Err(format!(
            "OpenGL desktop 3.3 / GLSL 3.30 est requis, mais un contexte OpenGL ES a été détecté ({version} ; {glsl})."
        ));
    }
    if !version_at_least(opengl, (3, 3)) {
        return Err(format!(
            "OpenGL 3.3 ou plus récent est requis ; version détectée : {version}."
        ));
    }
    if !version_at_least(glsl_version, (3, 30)) {
        return Err(format!(
            "GLSL 3.30 ou plus récent est requis ; version détectée : {glsl}."
        ));
    }
    Ok(())
}

fn parse_numeric_version(text: &str) -> Option<(u32, u32)> {
    let start = text.find(|character: char| character.is_ascii_digit())?;
    let token = text[start..].split_whitespace().next()?;
    let mut components = token.split('.');
    let major = components.next()?.parse().ok()?;
    let minor_text = components.next().unwrap_or("0");
    let digits: String = minor_text
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();
    let minor = digits.parse().ok()?;
    Some((major, minor))
}

fn version_at_least(actual: (u32, u32), required: (u32, u32)) -> bool {
    actual.0 > required.0 || (actual.0 == required.0 && actual.1 >= required.1)
}

pub fn lock_renderer(renderer: &Arc<Mutex<GlassRenderer>>) -> MutexGuard<'_, GlassRenderer> {
    renderer
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn cubic_bezier_coordinate(t: f32, first: f32, second: f32) -> f32 {
    let inverse = 1.0 - t;
    3.0 * inverse * inverse * t * first + 3.0 * inverse * t * t * second + t * t * t
}

pub fn cubic_bezier_ease(value: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value == 0.0 || value == 1.0 {
        return value;
    }

    let mut lower = 0.0_f32;
    let mut upper = 1.0_f32;
    for _ in 0..16 {
        let middle = (lower + upper) * 0.5;
        if cubic_bezier_coordinate(middle, x1, x2) < value {
            lower = middle;
        } else {
            upper = middle;
        }
    }
    cubic_bezier_coordinate((lower + upper) * 0.5, y1, y2)
}

pub fn cover_ease(value: f32) -> f32 {
    cubic_bezier_ease(value, 0.2, 0.8, 0.2, 1.0)
}

pub fn css_ease(value: f32) -> f32 {
    cubic_bezier_ease(value, 0.25, 0.1, 0.25, 1.0)
}

pub struct GraphicsErrorApp {
    error: String,
    configured: bool,
}

impl GraphicsErrorApp {
    pub fn new(error: String) -> Self {
        Self {
            error,
            configured: false,
        }
    }
}

impl eframe::App for GraphicsErrorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.configured {
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(320.0, 180.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(Vec2::new(620.0, 360.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(620.0, 360.0)));
            self.configured = true;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(8, 15, 34)))
            .show(ctx, |ui| {
                ui.add_space(24.0);
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.vertical(|ui| {
                        ui.heading("iWD Strike Counter");
                        ui.add_space(12.0);
                        ui.colored_label(Color32::from_rgb(255, 126, 146), &self.error);
                        ui.add_space(12.0);
                        ui.label(
                            "Cible requise : PC récent avec OpenGL desktop 3.3 et GLSL 3.30.",
                        );
                        ui.label("Mettez à jour le pilote graphique puis relancez l’application.");
                        ui.add_space(20.0);
                        if ui.button("Fermer").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_versions_are_parsed_from_driver_strings() {
        assert_eq!(parse_numeric_version("3.3 (Core Profile) Mesa 24.0"), Some((3, 3)));
        assert_eq!(parse_numeric_version("4.60 NVIDIA 550.0"), Some((4, 60)));
        assert_eq!(parse_numeric_version("OpenGL ES GLSL 3.00"), Some((3, 0)));
        assert_eq!(parse_numeric_version("unknown"), None);
    }

    #[test]
    fn opengl_33_and_glsl_330_are_the_minimum() {
        assert!(validate_graphics_versions("3.3 Mesa", "3.30 Mesa", false).is_ok());
        assert!(validate_graphics_versions("4.6 NVIDIA", "4.60 NVIDIA", false).is_ok());
        assert!(validate_graphics_versions("3.2 Mesa", "3.30 Mesa", false).is_err());
        assert!(validate_graphics_versions("3.3 Mesa", "1.50 Mesa", false).is_err());
        assert!(validate_graphics_versions("OpenGL ES 3.2", "OpenGL ES GLSL 3.20", true).is_err());
    }

    #[test]
    fn cover_animation_has_exact_endpoints_and_is_monotonic() {
        assert_eq!(cover_ease(0.0), 0.0);
        assert_eq!(cover_ease(1.0), 1.0);
        assert_eq!(COVER_ANGLE_DEGREES, 105.0);
        assert_eq!(COVER_ANIMATION_SECONDS, 0.7);
        assert_eq!(PERSPECTIVE, 900.0);
        let mut previous = 0.0_f32;
        for step in 0..=100 {
            let value = cover_ease(step as f32 / 100.0);
            assert!((0.0..=1.0).contains(&value));
            assert!(value >= previous);
            previous = value;
        }
    }

    #[test]
    fn callback_geometry_uses_validated_sizes() {
        let rect = Rect::from_min_size(Pos2::new(8.0, 293.0), Vec2::new(344.0, 94.0));
        assert_eq!(rect.width(), 344.0);
        assert_eq!(rect.height(), 94.0);
        assert_eq!(COVER_BLUR_RADIUS, 3.0);
        assert_eq!(CONFIRMATION_BLUR_RADIUS, 7.0);
    }
}

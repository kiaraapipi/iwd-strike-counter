// Prototype isolé : les appels OpenGL unsafe sont limités à ce fichier d'exemple.
#![allow(unsafe_code)]

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use eframe::egui_glow::{self, glow};
use glow::HasContext as _;
use std::sync::{Arc, Mutex, MutexGuard};

const COVER_ANGLE_DEGREES: f32 = 105.0;
const COVER_ANIMATION_SECONDS: f32 = 0.7;
const PERSPECTIVE: f32 = 900.0;
const NORMAL_SIZE: Vec2 = Vec2::new(360.0, 202.0);
const COMPACT_SIZE: Vec2 = Vec2::new(250.0, 80.0);
const SETTINGS_SIZE: Vec2 = Vec2::new(360.0, 560.0);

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
    precision highp float;

    in vec2 v_uv;
    out vec4 out_color;

    uniform sampler2D u_backdrop;
    uniform vec2 u_screen_size;
    uniform vec2 u_cover_size;
    uniform vec4 u_tint;
    uniform float u_blur_radius;
    uniform float u_side;

    float rounded_box_distance(vec2 point, vec2 size, float radius) {
        vec2 delta = abs(point - size * 0.5) - (size * 0.5 - vec2(radius));
        return length(max(delta, vec2(0.0)))
            + min(max(delta.x, delta.y), 0.0) - radius;
    }

    vec4 blurred_backdrop(vec2 uv) {
        vec2 texel_step = vec2(u_blur_radius) / u_screen_size;
        vec4 color = texture(u_backdrop, uv) * 0.2270270270;
        color += texture(u_backdrop, uv + vec2(1.3846153846 * texel_step.x, 0.0)) * 0.3162162162;
        color += texture(u_backdrop, uv - vec2(1.3846153846 * texel_step.x, 0.0)) * 0.3162162162;
        color += texture(u_backdrop, uv + vec2(0.0, 1.3846153846 * texel_step.y)) * 0.3162162162;
        color += texture(u_backdrop, uv - vec2(0.0, 1.3846153846 * texel_step.y)) * 0.3162162162;
        color += texture(u_backdrop, uv + vec2(3.2307692308 * texel_step.x, 0.0)) * 0.0702702703;
        color += texture(u_backdrop, uv - vec2(3.2307692308 * texel_step.x, 0.0)) * 0.0702702703;
        color += texture(u_backdrop, uv + vec2(0.0, 3.2307692308 * texel_step.y)) * 0.0702702703;
        color += texture(u_backdrop, uv - vec2(0.0, 3.2307692308 * texel_step.y)) * 0.0702702703;
        return color;
    }

    void main() {
        float border = 0.0;
        if (u_side < 0.5) {
            float signed_distance = rounded_box_distance(v_uv * u_cover_size, u_cover_size, 17.0);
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
}

struct GlassRenderer {
    program: glow::Program,
    vertex_array: glow::VertexArray,
    backdrop: glow::Texture,
    backdrop_size: [u32; 2],
    uniforms: Uniforms,
}

impl GlassRenderer {
    fn new(gl: &glow::Context) -> Result<Self, String> {
        let shader_version = egui_glow::ShaderVersion::get(gl);
        if !shader_version.is_new_shader_interface() {
            return Err(format!(
                "Interface de shader non prise en charge : {shader_version:?}"
            ));
        }

        unsafe {
            let program = gl.create_program()?;
            let vertex = compile_shader(gl, &shader_version, glow::VERTEX_SHADER, VERTEX_SHADER)?;
            let fragment =
                match compile_shader(gl, &shader_version, glow::FRAGMENT_SHADER, FRAGMENT_SHADER) {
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
                return Err(format!("Échec de liaison du shader : {link_log}"));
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
            };

            Ok(Self {
                program,
                vertex_array,
                backdrop,
                backdrop_size: [0, 0],
                uniforms,
            })
        }
    }

    fn paint(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        cover_rect: Rect,
        angle_radians: f32,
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
                3.0 * info.pixels_per_point,
            );

            self.draw_pass(gl, -7.0, 0.0, [0.29, 0.38, 0.50, 0.38]);
            self.draw_pass(gl, 0.0, 1.0, [0.28, 0.35, 0.45, 0.85]);
            self.draw_pass(gl, 7.0, 0.0, [0.75, 0.85, 1.00, 0.20]);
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

    fn destroy(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vertex_array);
            gl.delete_texture(self.backdrop);
        }
    }
}

fn compile_shader(
    gl: &glow::Context,
    version: &egui_glow::ShaderVersion,
    shader_type: u32,
    source: &str,
) -> Result<glow::Shader, String> {
    unsafe {
        let shader = gl.create_shader(shader_type)?;
        gl.shader_source(
            shader,
            &format!("{}\n{source}", version.version_declaration()),
        );
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            let log = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            return Err(format!("Échec de compilation du shader : {log}"));
        }
        Ok(shader)
    }
}

struct SpikeApp {
    glass: Option<Arc<Mutex<GlassRenderer>>>,
    initialization_error: Option<String>,
    cover_open: bool,
}

impl SpikeApp {
    fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        creation_context.egui_ctx.set_visuals(egui::Visuals::dark());
        let (glass, initialization_error) = match creation_context.gl.as_ref() {
            Some(gl) => match GlassRenderer::new(gl.as_ref()) {
                Ok(renderer) => (Some(Arc::new(Mutex::new(renderer))), None),
                Err(error) => (None, Some(error)),
            },
            None => (
                None,
                Some("Le backend OpenGL glow est indisponible.".to_string()),
            ),
        };
        Self {
            glass,
            initialization_error,
            cover_open: false,
        }
    }

    fn paint_stage(&self, ui: &mut egui::Ui, angle_radians: f32) {
        let stage_rect = ui.max_rect();
        let painter = ui.painter();
        painter.rect_filled(stage_rect, 0.0, Color32::from_rgb(8, 15, 34));
        paint_grid(painter, stage_rect);

        for (offset, color) in [
            (Vec2::new(-130.0, -80.0), Color32::from_rgb(240, 46, 145)),
            (Vec2::new(120.0, -20.0), Color32::from_rgb(85, 184, 255)),
            (Vec2::new(-70.0, 120.0), Color32::from_rgb(183, 140, 255)),
        ] {
            painter.circle_filled(stage_rect.center() + offset, 54.0, color);
        }

        let reset_rect = Rect::from_center_size(
            stage_rect.center() + Vec2::new(0.0, 40.0),
            Vec2::new(300.0, 74.0),
        );
        let cover_rect = reset_rect.expand(10.0);
        painter.rect_filled(reset_rect, 13.0, Color32::from_rgb(200, 40, 60));
        painter.text(
            reset_rect.center(),
            egui::Align2::CENTER_CENTER,
            "RESET",
            egui::FontId::proportional(20.0),
            Color32::WHITE,
        );

        if let Some(glass) = &self.glass {
            let glass = Arc::clone(glass);
            let callback = egui_glow::CallbackFn::new(move |info, painter| {
                let mut renderer = lock_unpoisoned(&glass);
                renderer.paint(painter.gl(), &info, cover_rect, angle_radians);
            });
            painter.add(egui::PaintCallback {
                rect: stage_rect,
                callback: Arc::new(callback),
            });
        }

        paint_hinge(painter, cover_rect, true);
        paint_hinge(painter, cover_rect, false);
        painter.text(
            Pos2::new(cover_rect.center().x, cover_rect.bottom() + 28.0),
            egui::Align2::CENTER_CENTER,
            "open here",
            egui::FontId::proportional(12.0),
            Color32::from_rgb(226, 232, 240),
        );
    }
}

impl eframe::App for SpikeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let linear_animation = ctx.animate_bool_with_time(
            egui::Id::new("v03_spike_cover"),
            self.cover_open,
            COVER_ANIMATION_SECONDS,
        );
        let eased_animation = cubic_bezier_ease(linear_animation);
        let angle_radians = (COVER_ANGLE_DEGREES * eased_animation).to_radians();
        if (0.0..1.0).contains(&linear_animation) {
            ctx.request_repaint();
        }

        egui::TopBottomPanel::top("spike_controls").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if self.cover_open {
                        "Fermer le couvercle"
                    } else {
                        "Ouvrir le couvercle"
                    })
                    .clicked()
                {
                    self.cover_open = !self.cover_open;
                }
                ui.label(format!("Angle : {:.1}°", angle_radians.to_degrees()));
                ui.label("Rust + egui + OpenGL, prototype isolé");
                ui.label(format!(
                    "Références : Normal {} × {}, Compact {} × {}, Paramètres {} × {}",
                    NORMAL_SIZE.x,
                    NORMAL_SIZE.y,
                    COMPACT_SIZE.x,
                    COMPACT_SIZE.y,
                    SETTINGS_SIZE.x,
                    SETTINGS_SIZE.y
                ));
            });
            if let Some(error) = &self.initialization_error {
                ui.colored_label(Color32::from_rgb(255, 126, 146), error);
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.paint_stage(ui, angle_radians);
        });
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        if let (Some(gl), Some(glass)) = (gl, &self.glass) {
            lock_unpoisoned(glass).destroy(gl);
        }
    }
}

fn paint_grid(painter: &egui::Painter, rect: Rect) {
    let color = Color32::from_rgb(24, 38, 64);
    let mut x = rect.left();
    while x <= rect.right() {
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            egui::Stroke::new(1.0_f32, color),
        );
        x += 32.0;
    }
    let mut y = rect.top();
    while y <= rect.bottom() {
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            egui::Stroke::new(1.0_f32, color),
        );
        y += 32.0;
    }
}

fn paint_hinge(painter: &egui::Painter, cover_rect: Rect, left: bool) {
    let x = if left {
        cover_rect.left() + 20.0
    } else {
        cover_rect.right() - 62.0
    };
    let rect = Rect::from_min_size(Pos2::new(x, cover_rect.top() - 25.0), Vec2::new(42.0, 29.0));
    painter.rect_filled(rect, 7.0, Color32::from_rgb(100, 116, 139));
    painter.rect_stroke(
        rect,
        7.0,
        egui::Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)),
    );
    for offset in [12.0, 30.0] {
        painter.circle_filled(
            Pos2::new(rect.left() + offset, rect.center().y + 5.0),
            2.5,
            Color32::from_rgb(30, 41, 59),
        );
    }
}

fn lock_unpoisoned<T>(mutex: &Arc<Mutex<T>>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn cubic_bezier_coordinate(t: f32, first: f32, second: f32) -> f32 {
    let inverse = 1.0 - t;
    3.0 * inverse * inverse * t * first + 3.0 * inverse * t * t * second + t * t * t
}

fn cubic_bezier_ease(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value == 0.0 || value == 1.0 {
        return value;
    }

    let mut lower = 0.0_f32;
    let mut upper = 1.0_f32;
    for _ in 0..16 {
        let middle = (lower + upper) * 0.5;
        if cubic_bezier_coordinate(middle, 0.2, 0.2) < value {
            lower = middle;
        } else {
            upper = middle;
        }
    }
    cubic_bezier_coordinate((lower + upper) * 0.5, 0.8, 1.0)
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([520.0, 720.0])
            .with_min_inner_size([480.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "iWD Strike Counter - spike rendu Rust v0.3",
        options,
        Box::new(|creation_context| Box::new(SpikeApp::new(creation_context))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validated_dimensions_remain_explicit() {
        assert_eq!(NORMAL_SIZE, Vec2::new(360.0, 202.0));
        assert_eq!(COMPACT_SIZE, Vec2::new(250.0, 80.0));
        assert_eq!(SETTINGS_SIZE, Vec2::new(360.0, 560.0));
    }

    #[test]
    fn cover_animation_has_exact_endpoints() {
        assert_eq!(cubic_bezier_ease(0.0), 0.0);
        assert_eq!(cubic_bezier_ease(1.0), 1.0);
        assert_eq!(COVER_ANGLE_DEGREES, 105.0);
        assert_eq!(COVER_ANIMATION_SECONDS, 0.7);
        assert_eq!(PERSPECTIVE, 900.0);
    }

    #[test]
    fn cover_easing_is_monotonic_and_bounded() {
        let mut previous = 0.0_f32;
        for step in 0..=100 {
            let value = cubic_bezier_ease(step as f32 / 100.0);
            assert!((0.0..=1.0).contains(&value));
            assert!(value >= previous);
            previous = value;
        }
    }
}

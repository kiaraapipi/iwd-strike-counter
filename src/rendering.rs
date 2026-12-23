#![allow(unsafe_code)]

use eframe::egui::{self, Color32, Rect, Vec2};
use eframe::egui_glow::glow;
use glow::HasContext as _;
use std::sync::{Arc, Mutex, MutexGuard};

pub const COVER_ANGLE_DEGREES: f32 = 105.0;
pub const COVER_ANIMATION_SECONDS: f32 = 0.7;
pub const PERSPECTIVE: f32 = 900.0;
pub const COVER_BLUR_RADIUS: f32 = 3.0;
pub const CONFIRMATION_BLUR_RADIUS: f32 = 7.0;
pub const COVER_FACE_RADIUS: f32 = 17.0;
pub const COVER_FRONT_Z: f32 = 7.0;
pub const COVER_BACK_Z: f32 = -7.0;
pub const COVER_SIDE_INSET_X: f32 = 9.0;
pub const COVER_SIDE_BOTTOM: f32 = -6.0;
pub const COVER_SIDE_HEIGHT: f32 = 13.0;
pub const COVER_SIDE_RADIUS: f32 = 11.0;
const BLUR_TAPS: usize = 17;
const BLUR_SUPPORT_SIGMAS: f32 = 3.0;

const COVER_VERTEX_SHADER: &str = r#"
    const vec2 QUAD[6] = vec2[6](
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
        vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)
    );

    out vec2 v_uv;
    out vec2 v_local;

    uniform vec2 u_viewport_origin;
    uniform vec2 u_viewport_size;
    uniform vec2 u_hinge;
    uniform vec2 u_perspective_origin;
    uniform vec2 u_local_min;
    uniform vec2 u_local_size;
    uniform float u_angle;
    uniform float u_perspective;
    uniform float u_z_offset;

    void main() {
        vec2 uv = QUAD[gl_VertexID];
        v_uv = uv;
        vec3 local = vec3(
            mix(u_local_min.x, u_local_min.x + u_local_size.x, uv.x),
            mix(u_local_min.y, u_local_min.y + u_local_size.y, uv.y),
            u_z_offset
        );
        v_local = local.xy;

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

const COVER_FRAGMENT_SHADER: &str = r#"
    in vec2 v_uv;
    in vec2 v_local;
    out vec4 out_color;

    uniform sampler2D u_backdrop;
    uniform vec2 u_screen_size;
    uniform vec2 u_cover_size;
    uniform vec2 u_shape_min;
    uniform vec2 u_shape_size;
    uniform vec4 u_tint;
    uniform float u_shape_radius;
    uniform float u_bottom_only;
    uniform float u_pass;
    uniform float u_replace;
    uniform float u_shadow_sigma;
    uniform float u_pixels_per_point;

    vec4 premultiply(vec4 color) {
        return vec4(color.rgb * color.a, color.a);
    }

    vec4 over(vec4 source, vec4 destination) {
        return source + destination * (1.0 - source.a);
    }

    float rounded_box_distance(vec2 point, vec2 size, float radius) {
        float r = min(radius, min(size.x, size.y) * 0.5);
        vec2 delta = abs(point - size * 0.5) - (size * 0.5 - vec2(r));
        return length(max(delta, vec2(0.0)))
            + min(max(delta.x, delta.y), 0.0) - r;
    }

    // Distance positive à l'intérieur. Les coins hauts restent droits et les
    // deux coins bas utilisent le rayon CSS du bandeau.
    float bottom_rounded_inside_distance(vec2 point, vec2 size, float radius) {
        float r = min(radius, min(size.x * 0.5, size.y));
        float distance_to_edge = min(
            min(point.x, size.x - point.x),
            min(point.y, size.y - point.y)
        );
        if (point.y > size.y - r && point.x < r) {
            distance_to_edge = min(
                distance_to_edge,
                r - length(point - vec2(r, size.y - r))
            );
        }
        if (point.y > size.y - r && point.x > size.x - r) {
            distance_to_edge = min(
                distance_to_edge,
                r - length(point - vec2(size.x - r, size.y - r))
            );
        }
        return distance_to_edge;
    }

    float inside_distance(vec2 point) {
        vec2 local_point = point - u_shape_min;
        if (u_bottom_only > 0.5) {
            return bottom_rounded_inside_distance(local_point, u_shape_size, u_shape_radius);
        }
        return -rounded_box_distance(local_point, u_shape_size, u_shape_radius);
    }

    float linear_position(vec2 point, vec2 size, float angle_degrees) {
        float angle = radians(angle_degrees);
        vec2 direction = vec2(sin(angle), -cos(angle));
        vec2 centered = point - size * 0.5;
        float denominator = abs(size.x * direction.x) + abs(size.y * direction.y);
        if (denominator <= 0.00001) {
            return 0.0;
        }
        return clamp(0.5 + dot(centered, direction) / denominator, 0.0, 1.0);
    }

    vec4 gradient_135(vec2 point, vec2 size, bool front) {
        float position = linear_position(point, size, 135.0);
        if (front) {
            vec4 first = premultiply(vec4(1.0, 1.0, 1.0, 0.2196078431));
            vec4 middle = premultiply(vec4(0.749, 0.859, 0.996, 0.0705882353));
            vec4 last = premultiply(vec4(1.0, 1.0, 1.0, 0.1803921569));
            return position < 0.42
                ? mix(first, middle, position / 0.42)
                : mix(middle, last, (position - 0.42) / 0.58);
        }
        return mix(
            premultiply(vec4(0.580, 0.639, 0.722, 0.2196078431)),
            premultiply(vec4(0.200, 0.255, 0.333, 0.4)),
            position
        );
    }

    vec2 inverse_rotate(vec2 point, vec2 center, float angle_degrees) {
        float angle = -radians(angle_degrees);
        vec2 delta = point - center;
        return center + vec2(
            cos(angle) * delta.x - sin(angle) * delta.y,
            sin(angle) * delta.x + cos(angle) * delta.y
        );
    }

    vec4 rounded_highlight(
        vec2 point,
        vec2 center,
        vec2 size,
        float radius,
        float angle,
        bool horizontal
    ) {
        vec2 local = inverse_rotate(point, center, angle);
        vec2 shape_point = local - (center - size * 0.5);
        float distance = -rounded_box_distance(shape_point, size, radius);
        float antialias = 0.7 / max(u_pixels_per_point, 0.1);
        float coverage = smoothstep(-antialias, antialias, distance);
        if (coverage <= 0.0) {
            return vec4(0.0);
        }
        float position = horizontal
            ? clamp(shape_point.x / size.x, 0.0, 1.0)
            : clamp(shape_point.y / size.y, 0.0, 1.0);
        vec4 color;
        if (horizontal) {
            vec4 transparent = vec4(0.0);
            vec4 middle = premultiply(vec4(1.0, 1.0, 1.0, 0.6666666667));
            color = position < 0.5
                ? mix(transparent, middle, position * 2.0)
                : mix(middle, transparent, (position - 0.5) * 2.0);
        } else {
            color = mix(
                premultiply(vec4(1.0, 1.0, 1.0, 0.3333333333)),
                vec4(0.0),
                position
            );
        }
        return color * coverage;
    }

    vec4 front_source(vec2 point, float coverage, float border) {
        vec4 color = gradient_135(point, u_cover_size, true) * coverage;

        // Ombres internes CSS approchées dans le repère local de la face.
        float top = exp(-max(point.y - 2.0, 0.0) / 2.0)
            * (1.0 - smoothstep(0.0, 5.0, point.y));
        float bottom = exp(-max(u_cover_size.y - point.y - 3.0, 0.0) / 2.5)
            * (1.0 - smoothstep(0.0, 8.0, u_cover_size.y - point.y));
        color = over(premultiply(vec4(1.0, 1.0, 1.0, 0.5333333333)) * top * coverage, color);
        color = over(premultiply(vec4(0.580, 0.639, 0.722, 0.2666666667)) * bottom * coverage, color);
        color = over(premultiply(vec4(0.886, 0.910, 0.941, 0.6)) * border * coverage, color);

        vec2 left_top = vec2(-u_cover_size.x * 0.5, 0.0);
        vec2 horizontal_center = left_top + vec2(u_cover_size.x * 0.5, 11.5);
        color = over(
            rounded_highlight(
                v_local,
                horizontal_center,
                vec2(u_cover_size.x - 28.0, 3.0),
                1.5,
                -7.0,
                true
            ),
            color
        );
        vec2 vertical_center = left_top + vec2(26.0, u_cover_size.y * 0.5);
        color = over(
            rounded_highlight(
                v_local,
                vertical_center,
                vec2(8.0, u_cover_size.y - 32.0),
                4.0,
                12.0,
                false
            ),
            color
        );
        return color;
    }

    void main() {
        vec2 shape_point = v_local - u_shape_min;
        float distance = inside_distance(v_local);
        float antialias = 0.7 / max(u_pixels_per_point, 0.1);
        float coverage = smoothstep(-antialias, antialias, distance);

        if (u_pass > 3.5) {
            float outside = max(-distance, 0.0);
            float sigma = max(u_shadow_sigma, 0.1);
            float shadow = exp(-0.5 * pow(outside / sigma, 2.0));
            out_color = vec4(u_tint.rgb * u_tint.a * shadow, u_tint.a * shadow);
            return;
        }
        if (coverage <= 0.0) {
            discard;
        }

        float border_width = u_pass > 0.5 && u_pass < 1.5 ? 1.0 : 2.0;
        float border = 1.0 - smoothstep(
            border_width - antialias,
            border_width + antialias,
            distance
        );
        vec4 source;
        if (u_pass < 0.5) {
            source = gradient_135(shape_point, u_shape_size, false) * coverage;
            source = over(
                premultiply(vec4(0.796, 0.835, 0.882, 0.4)) * border * coverage,
                source
            );
        } else if (u_pass < 1.5) {
            float position = clamp(shape_point.y / u_shape_size.y, 0.0, 1.0);
            source = mix(
                premultiply(vec4(0.796, 0.835, 0.882, 0.5333333333)),
                premultiply(vec4(0.278, 0.333, 0.412, 0.8)),
                position
            ) * coverage;
            source = over(
                premultiply(vec4(0.796, 0.835, 0.882, 0.3333333333)) * border * coverage,
                source
            );
        } else if (u_pass < 2.5) {
            source = front_source(shape_point, coverage, border);
        } else {
            source = premultiply(u_tint) * coverage;
        }

        if (u_replace > 0.5) {
            vec2 backdrop_uv = gl_FragCoord.xy / u_screen_size;
            vec4 backdrop = texture(u_backdrop, backdrop_uv);
            out_color = over(source, backdrop);
        } else {
            out_color = source;
        }
    }
"#;

const FULLSCREEN_VERTEX_SHADER: &str = r#"
    const vec2 QUAD[6] = vec2[6](
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
        vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)
    );
    out vec2 v_uv;
    void main() {
        vec2 point = QUAD[gl_VertexID];
        v_uv = point * 0.5 + 0.5;
        gl_Position = vec4(point, 0.0, 1.0);
    }
"#;

const BLUR_FRAGMENT_SHADER: &str = r#"
    in vec2 v_uv;
    out vec4 out_color;
    uniform sampler2D u_source;
    uniform vec2 u_step;
    const float WEIGHTS[17] = float[17](
        0.001664182, 0.004777995, 0.011918401, 0.025829597,
        0.048634517, 0.079560759, 0.113078639, 0.139633481,
        0.149804858, 0.139633481, 0.113078639, 0.079560759,
        0.048634517, 0.025829597, 0.011918401, 0.004777995,
        0.001664182
    );

    vec4 sample_window(vec2 uv) {
        if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
            return vec4(0.0);
        }
        return texture(u_source, uv);
    }

    void main() {
        vec4 color = vec4(0.0);
        for (int index = 0; index < 17; ++index) {
            float offset = float(index - 8);
            color += sample_window(v_uv + u_step * offset) * WEIGHTS[index];
        }
        out_color = color;
    }
"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsDiagnostic {
    pub version: String,
    pub glsl: String,
    pub vendor: String,
    pub renderer: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PassKind {
    Back,
    Side,
    Front,
    Confirmation,
    Shadow,
}

impl PassKind {
    fn shader_value(self) -> f32 {
        match self {
            Self::Back => 0.0,
            Self::Side => 1.0,
            Self::Front => 2.0,
            Self::Confirmation => 3.0,
            Self::Shadow => 4.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct RenderPass {
    kind: PassKind,
    local_min: [f32; 2],
    local_size: [f32; 2],
    shape_min: [f32; 2],
    shape_size: [f32; 2],
    shape_radius: f32,
    bottom_only: bool,
    z_offset: f32,
    depth: f32,
    order: usize,
    tint: [f32; 4],
    shadow_sigma: f32,
    prepare_blur: bool,
}

impl RenderPass {
    #[allow(clippy::too_many_arguments)]
    fn new(
        kind: PassKind,
        local_min: [f32; 2],
        local_size: [f32; 2],
        shape_min: [f32; 2],
        shape_size: [f32; 2],
        shape_radius: f32,
        bottom_only: bool,
        z_offset: f32,
        depth: f32,
        order: usize,
    ) -> Self {
        Self {
            kind,
            local_min,
            local_size,
            shape_min,
            shape_size,
            shape_radius,
            bottom_only,
            z_offset,
            depth,
            order,
            tint: [0.0; 4],
            shadow_sigma: 1.0,
            prepare_blur: false,
        }
    }

    fn prepares_blur(mut self) -> Self {
        self.prepare_blur = true;
        self
    }

    fn shadow(mut self, alpha: f32, sigma: f32) -> Self {
        self.kind = PassKind::Shadow;
        self.tint = [0.0, 0.0, 0.0, alpha];
        self.shadow_sigma = sigma;
        self
    }
}

struct CoverUniforms {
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
    local_min: Option<glow::UniformLocation>,
    local_size: Option<glow::UniformLocation>,
    shape_min: Option<glow::UniformLocation>,
    shape_size: Option<glow::UniformLocation>,
    shape_radius: Option<glow::UniformLocation>,
    bottom_only: Option<glow::UniformLocation>,
    pass: Option<glow::UniformLocation>,
    tint: Option<glow::UniformLocation>,
    replace: Option<glow::UniformLocation>,
    shadow_sigma: Option<glow::UniformLocation>,
    pixels_per_point: Option<glow::UniformLocation>,
}

struct BlurUniforms {
    source: Option<glow::UniformLocation>,
    step: Option<glow::UniformLocation>,
}

struct BlurTarget {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
}

pub struct GlassRenderer {
    cover_program: glow::Program,
    blur_program: glow::Program,
    cover_vertex_array: glow::VertexArray,
    blur_vertex_array: glow::VertexArray,
    backdrop: BlurTarget,
    blur_work: BlurTarget,
    backdrop_size: [u32; 2],
    cover_uniforms: CoverUniforms,
    blur_uniforms: BlurUniforms,
    diagnostic: GraphicsDiagnostic,
    blur_failed: bool,
}

impl GlassRenderer {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let diagnostic = diagnose(gl)?;
        unsafe {
            let cover_program = create_program(gl, COVER_VERTEX_SHADER, COVER_FRAGMENT_SHADER)?;
            let blur_program = match create_program(
                gl,
                FULLSCREEN_VERTEX_SHADER,
                BLUR_FRAGMENT_SHADER,
            ) {
                Ok(program) => program,
                Err(error) => {
                    gl.delete_program(cover_program);
                    return Err(error);
                }
            };
            let cover_vertex_array = gl.create_vertex_array()?;
            let blur_vertex_array = match gl.create_vertex_array() {
                Ok(array) => array,
                Err(error) => {
                    gl.delete_vertex_array(cover_vertex_array);
                    gl.delete_program(cover_program);
                    gl.delete_program(blur_program);
                    return Err(error);
                }
            };
            let backdrop = match create_blur_target(gl) {
                Ok(target) => target,
                Err(error) => {
                    gl.delete_vertex_array(cover_vertex_array);
                    gl.delete_vertex_array(blur_vertex_array);
                    gl.delete_program(cover_program);
                    gl.delete_program(blur_program);
                    return Err(error);
                }
            };
            let blur_work = match create_blur_target(gl) {
                Ok(target) => target,
                Err(error) => {
                    delete_blur_target(gl, &backdrop);
                    gl.delete_vertex_array(cover_vertex_array);
                    gl.delete_vertex_array(blur_vertex_array);
                    gl.delete_program(cover_program);
                    gl.delete_program(blur_program);
                    return Err(error);
                }
            };

            let cover_uniforms = CoverUniforms {
                backdrop: gl.get_uniform_location(cover_program, "u_backdrop"),
                screen_size: gl.get_uniform_location(cover_program, "u_screen_size"),
                viewport_origin: gl.get_uniform_location(cover_program, "u_viewport_origin"),
                viewport_size: gl.get_uniform_location(cover_program, "u_viewport_size"),
                cover_size: gl.get_uniform_location(cover_program, "u_cover_size"),
                hinge: gl.get_uniform_location(cover_program, "u_hinge"),
                perspective_origin: gl.get_uniform_location(cover_program, "u_perspective_origin"),
                angle: gl.get_uniform_location(cover_program, "u_angle"),
                perspective: gl.get_uniform_location(cover_program, "u_perspective"),
                z_offset: gl.get_uniform_location(cover_program, "u_z_offset"),
                local_min: gl.get_uniform_location(cover_program, "u_local_min"),
                local_size: gl.get_uniform_location(cover_program, "u_local_size"),
                shape_min: gl.get_uniform_location(cover_program, "u_shape_min"),
                shape_size: gl.get_uniform_location(cover_program, "u_shape_size"),
                shape_radius: gl.get_uniform_location(cover_program, "u_shape_radius"),
                bottom_only: gl.get_uniform_location(cover_program, "u_bottom_only"),
                pass: gl.get_uniform_location(cover_program, "u_pass"),
                tint: gl.get_uniform_location(cover_program, "u_tint"),
                replace: gl.get_uniform_location(cover_program, "u_replace"),
                shadow_sigma: gl.get_uniform_location(cover_program, "u_shadow_sigma"),
                pixels_per_point: gl.get_uniform_location(cover_program, "u_pixels_per_point"),
            };
            let blur_uniforms = BlurUniforms {
                source: gl.get_uniform_location(blur_program, "u_source"),
                step: gl.get_uniform_location(blur_program, "u_step"),
            };

            Ok(Self {
                cover_program,
                blur_program,
                cover_vertex_array,
                blur_vertex_array,
                backdrop,
                blur_work,
                backdrop_size: [0, 0],
                cover_uniforms,
                blur_uniforms,
                diagnostic,
                blur_failed: false,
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
        if !self.begin_paint(gl, info, cover_rect, angle_radians) {
            return;
        }
        let size = [cover_rect.width(), cover_rect.height()];
        let face_min = [-size[0] * 0.5, 0.0];
        let side_size = [
            size[0] - 2.0 * COVER_SIDE_INSET_X,
            COVER_SIDE_HEIGHT,
        ];
        let side_min = [
            -side_size[0] * 0.5,
            size[1] - COVER_SIDE_HEIGHT - COVER_SIDE_BOTTOM,
        ];
        let front_depth = rotated_depth(size[1] * 0.5, COVER_FRONT_Z, angle_radians);
        let back_depth = rotated_depth(size[1] * 0.5, COVER_BACK_Z, angle_radians);
        let side_depth = rotated_depth(
            side_min[1] + side_size[1] * 0.5,
            0.0,
            angle_radians,
        );

        let back = RenderPass::new(
            PassKind::Back,
            face_min,
            size,
            face_min,
            size,
            COVER_FACE_RADIUS,
            false,
            COVER_BACK_Z,
            back_depth,
            1,
        );
        let front = RenderPass::new(
            PassKind::Front,
            face_min,
            size,
            face_min,
            size,
            COVER_FACE_RADIUS,
            false,
            COVER_FRONT_Z,
            front_depth,
            1,
        );
        let front_shadow = RenderPass::new(
            PassKind::Front,
            [face_min[0] - 48.0, face_min[1] - 36.0],
            [size[0] + 96.0, size[1] + 96.0],
            [face_min[0], face_min[1] + 12.0],
            size,
            COVER_FACE_RADIUS,
            false,
            COVER_FRONT_Z,
            front_depth - 0.001,
            0,
        )
        .shadow(0.5333333333, 12.0)
        .prepares_blur();
        let side = RenderPass::new(
            PassKind::Side,
            side_min,
            side_size,
            side_min,
            side_size,
            COVER_SIDE_RADIUS,
            true,
            0.0,
            side_depth,
            1,
        );
        let side_shadow = RenderPass::new(
            PassKind::Side,
            [side_min[0] - 16.0, side_min[1] - 11.0],
            [side_size[0] + 32.0, side_size[1] + 32.0],
            [side_min[0], side_min[1] + 5.0],
            side_size,
            COVER_SIDE_RADIUS,
            true,
            0.0,
            side_depth - 0.001,
            0,
        )
        .shadow(0.5333333333, 4.0);
        let mut passes = [back, front_shadow, front, side_shadow, side];
        passes.sort_unstable_by(|first, second| {
            first
                .depth
                .total_cmp(&second.depth)
                .then_with(|| first.order.cmp(&second.order))
        });

        let mut blur_ready = false;
        for pass in passes {
            if pass.prepare_blur {
                blur_ready = self.prepare_blur(gl, info, COVER_BLUR_RADIUS);
            }
            let replace = blur_ready && pass.kind == PassKind::Front && pass.order == 1;
            self.draw_pass(gl, info, &pass, replace);
        }
        self.end_paint(gl, info);
    }

    pub fn paint_confirmation(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        panel_rect: Rect,
    ) {
        if !self.begin_paint(gl, info, panel_rect, 0.0) {
            return;
        }
        let blur_ready = self.prepare_blur(gl, info, CONFIRMATION_BLUR_RADIUS);
        let size = [panel_rect.width(), panel_rect.height()];
        let minimum = [-size[0] * 0.5, 0.0];
        let mut pass = RenderPass::new(
            PassKind::Confirmation,
            minimum,
            size,
            minimum,
            size,
            0.0,
            false,
            0.0,
            0.0,
            0,
        );
        pass.tint = [8.0 / 255.0, 15.0 / 255.0, 34.0 / 255.0, 0.9098039216];
        self.draw_pass(gl, info, &pass, blur_ready);
        self.end_paint(gl, info);
    }

    fn begin_paint(
        &self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        rect: Rect,
        angle_radians: f32,
    ) -> bool {
        let viewport = info.viewport_in_pixels();
        if viewport.width_px <= 0
            || viewport.height_px <= 0
            || info.screen_size_px[0] == 0
            || info.screen_size_px[1] == 0
            || rect.width() <= 0.0
            || rect.height() <= 0.0
        {
            return false;
        }
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.color_mask(true, true, true, true);
            gl.viewport(
                viewport.left_px,
                viewport.from_bottom_px,
                viewport.width_px,
                viewport.height_px,
            );
            gl.use_program(Some(self.cover_program));
            gl.bind_vertex_array(Some(self.cover_vertex_array));
            gl.active_texture(glow::TEXTURE0);

            let uniforms = &self.cover_uniforms;
            gl.uniform_1_i32(uniforms.backdrop.as_ref(), 0);
            gl.uniform_2_f32(
                uniforms.screen_size.as_ref(),
                info.screen_size_px[0] as f32,
                info.screen_size_px[1] as f32,
            );
            gl.uniform_2_f32(
                uniforms.viewport_origin.as_ref(),
                info.viewport.min.x,
                info.viewport.min.y,
            );
            gl.uniform_2_f32(
                uniforms.viewport_size.as_ref(),
                info.viewport.width(),
                info.viewport.height(),
            );
            gl.uniform_2_f32(uniforms.cover_size.as_ref(), rect.width(), rect.height());
            gl.uniform_2_f32(uniforms.hinge.as_ref(), rect.center().x, rect.top());
            gl.uniform_2_f32(
                uniforms.perspective_origin.as_ref(),
                rect.center().x,
                rect.center().y,
            );
            gl.uniform_1_f32(uniforms.angle.as_ref(), angle_radians);
            gl.uniform_1_f32(uniforms.perspective.as_ref(), PERSPECTIVE);
            gl.uniform_1_f32(uniforms.pixels_per_point.as_ref(), info.pixels_per_point);
        }
        true
    }

    fn draw_pass(
        &self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        pass: &RenderPass,
        replace: bool,
    ) {
        unsafe {
            let viewport = info.viewport_in_pixels();
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(
                viewport.left_px,
                viewport.from_bottom_px,
                viewport.width_px,
                viewport.height_px,
            );
            gl.disable(glow::SCISSOR_TEST);
            gl.use_program(Some(self.cover_program));
            gl.bind_vertex_array(Some(self.cover_vertex_array));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.backdrop.texture));
            if replace {
                gl.disable(glow::BLEND);
            } else {
                gl.enable(glow::BLEND);
                gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);
                gl.blend_func_separate(
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                    glow::ONE_MINUS_DST_ALPHA,
                    glow::ONE,
                );
            }

            let uniforms = &self.cover_uniforms;
            gl.uniform_1_f32(uniforms.z_offset.as_ref(), pass.z_offset);
            gl.uniform_2_f32(
                uniforms.local_min.as_ref(),
                pass.local_min[0],
                pass.local_min[1],
            );
            gl.uniform_2_f32(
                uniforms.local_size.as_ref(),
                pass.local_size[0],
                pass.local_size[1],
            );
            gl.uniform_2_f32(
                uniforms.shape_min.as_ref(),
                pass.shape_min[0],
                pass.shape_min[1],
            );
            gl.uniform_2_f32(
                uniforms.shape_size.as_ref(),
                pass.shape_size[0],
                pass.shape_size[1],
            );
            gl.uniform_1_f32(uniforms.shape_radius.as_ref(), pass.shape_radius);
            gl.uniform_1_f32(
                uniforms.bottom_only.as_ref(),
                if pass.bottom_only { 1.0 } else { 0.0 },
            );
            gl.uniform_1_f32(uniforms.pass.as_ref(), pass.kind.shader_value());
            gl.uniform_4_f32(
                uniforms.tint.as_ref(),
                pass.tint[0],
                pass.tint[1],
                pass.tint[2],
                pass.tint[3],
            );
            gl.uniform_1_f32(
                uniforms.replace.as_ref(),
                if replace { 1.0 } else { 0.0 },
            );
            gl.uniform_1_f32(uniforms.shadow_sigma.as_ref(), pass.shadow_sigma);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    fn prepare_blur(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        radius: f32,
    ) -> bool {
        if self.blur_failed {
            return false;
        }
        match self.try_prepare_blur(gl, info, radius) {
            Ok(()) => true,
            Err(error) => {
                self.blur_failed = true;
                eprintln!("iWD Strike Counter : flou OpenGL désactivé : {error}");
                false
            }
        }
    }

    fn try_prepare_blur(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        radius: f32,
    ) -> Result<(), String> {
        let width = info.screen_size_px[0];
        let height = info.screen_size_px[1];
        if width == 0 || height == 0 {
            return Err("viewport vide".into());
        }
        unsafe {
            if self.backdrop_size != [width, height] {
                allocate_blur_target(gl, &self.backdrop, width, height)?;
                if let Err(error) = allocate_blur_target(gl, &self.blur_work, width, height) {
                    self.backdrop_size = [0, 0];
                    return Err(error);
                }
                self.backdrop_size = [width, height];
            }

            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.color_mask(true, true, true, true);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.backdrop.texture));
            gl.copy_tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                0,
                0,
                width as i32,
                height as i32,
            );

            gl.use_program(Some(self.blur_program));
            gl.bind_vertex_array(Some(self.blur_vertex_array));
            gl.uniform_1_i32(self.blur_uniforms.source.as_ref(), 0);
            gl.viewport(0, 0, width as i32, height as i32);
            let step = blur_step(radius, info.pixels_per_point);

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.blur_work.framebuffer));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.backdrop.texture));
            gl.uniform_2_f32(self.blur_uniforms.step.as_ref(), step / width as f32, 0.0);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.backdrop.framebuffer));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.blur_work.texture));
            gl.uniform_2_f32(self.blur_uniforms.step.as_ref(), 0.0, step / height as f32);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);

            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.backdrop.texture));
        }
        Ok(())
    }

    fn end_paint(&self, gl: &glow::Context, info: &egui::PaintCallbackInfo) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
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
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }

    pub fn destroy(&self, gl: &glow::Context) {
        unsafe {
            delete_blur_target(gl, &self.backdrop);
            delete_blur_target(gl, &self.blur_work);
            gl.delete_vertex_array(self.cover_vertex_array);
            gl.delete_vertex_array(self.blur_vertex_array);
            gl.delete_program(self.cover_program);
            gl.delete_program(self.blur_program);
        }
    }
}

fn rotated_depth(local_y: f32, z_offset: f32, angle_radians: f32) -> f32 {
    local_y * angle_radians.sin() + z_offset * angle_radians.cos()
}

fn blur_step(radius: f32, pixels_per_point: f32) -> f32 {
    BLUR_SUPPORT_SIGMAS * radius * pixels_per_point / ((BLUR_TAPS as f32 - 1.0) * 0.5)
}

unsafe fn create_blur_target(gl: &glow::Context) -> Result<BlurTarget, String> {
    let texture = gl.create_texture()?;
    let framebuffer = match gl.create_framebuffer() {
        Ok(framebuffer) => framebuffer,
        Err(error) => {
            gl.delete_texture(texture);
            return Err(error);
        }
    };
    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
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
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
    gl.framebuffer_texture_2d(
        glow::FRAMEBUFFER,
        glow::COLOR_ATTACHMENT0,
        glow::TEXTURE_2D,
        Some(texture),
        0,
    );
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    Ok(BlurTarget {
        texture,
        framebuffer,
    })
}

unsafe fn allocate_blur_target(
    gl: &glow::Context,
    target: &BlurTarget,
    width: u32,
    height: u32,
) -> Result<(), String> {
    gl.bind_texture(glow::TEXTURE_2D, Some(target.texture));
    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA8 as i32,
        width as i32,
        height as i32,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        None,
    );
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));
    let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    if status != glow::FRAMEBUFFER_COMPLETE {
        return Err(format!("framebuffer de flou incomplet : 0x{status:x}"));
    }
    Ok(())
}

unsafe fn delete_blur_target(gl: &glow::Context, target: &BlurTarget) {
    gl.delete_framebuffer(target.framebuffer);
    gl.delete_texture(target.texture);
}

unsafe fn create_program(
    gl: &glow::Context,
    vertex_source: &str,
    fragment_source: &str,
) -> Result<glow::Program, String> {
    let vertex = compile_shader(gl, glow::VERTEX_SHADER, vertex_source)?;
    let fragment = match compile_shader(gl, glow::FRAGMENT_SHADER, fragment_source) {
        Ok(shader) => shader,
        Err(error) => {
            gl.delete_shader(vertex);
            return Err(error);
        }
    };
    let program = match gl.create_program() {
        Ok(program) => program,
        Err(error) => {
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            return Err(error);
        }
    };
    gl.attach_shader(program, vertex);
    gl.attach_shader(program, fragment);
    gl.link_program(program);
    let linked = gl.get_program_link_status(program);
    let log = gl.get_program_info_log(program);
    gl.detach_shader(program, vertex);
    gl.detach_shader(program, fragment);
    gl.delete_shader(vertex);
    gl.delete_shader(fragment);
    if !linked {
        gl.delete_program(program);
        return Err(format!("Échec de liaison du shader OpenGL : {log}"));
    }
    Ok(program)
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

fn validate_graphics_versions(version: &str, glsl: &str, embedded: bool) -> Result<(), String> {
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
                        ui.label("Cible requise : PC récent avec OpenGL desktop 3.3 et GLSL 3.30.");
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
    use eframe::egui::Pos2;

    #[test]
    fn numeric_versions_are_parsed_from_driver_strings() {
        assert_eq!(
            parse_numeric_version("3.3 (Core Profile) Mesa 24.0"),
            Some((3, 3))
        );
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
        assert_eq!(COVER_FACE_RADIUS, 17.0);
        assert_eq!(COVER_FRONT_Z, 7.0);
        assert_eq!(COVER_BACK_Z, -7.0);
        assert_eq!(COVER_SIDE_INSET_X, 9.0);
        assert_eq!(COVER_SIDE_BOTTOM, -6.0);
        assert_eq!(COVER_SIDE_HEIGHT, 13.0);
        assert_eq!(COVER_SIDE_RADIUS, 11.0);
        assert_eq!(BLUR_TAPS, 17);
    }

    #[test]
    fn cover_depth_orders_the_faces_at_closed_and_open_angles() {
        let height = 94.0;
        let side_center_y = height - COVER_SIDE_HEIGHT - COVER_SIDE_BOTTOM
            + COVER_SIDE_HEIGHT * 0.5;
        let closed_front = rotated_depth(height * 0.5, COVER_FRONT_Z, 0.0);
        let closed_back = rotated_depth(height * 0.5, COVER_BACK_Z, 0.0);
        let closed_side = rotated_depth(side_center_y, 0.0, 0.0);
        assert!(closed_back < closed_side && closed_side < closed_front);

        let angle = COVER_ANGLE_DEGREES.to_radians();
        let open_front = rotated_depth(height * 0.5, COVER_FRONT_Z, angle);
        let open_back = rotated_depth(height * 0.5, COVER_BACK_Z, angle);
        let open_side = rotated_depth(side_center_y, 0.0, angle);
        assert!(open_front < open_back && open_back < open_side);
    }

    #[test]
    fn gaussian_blur_supports_three_sigmas_at_every_dpi() {
        assert_eq!(blur_step(3.0, 1.0), 1.125);
        assert_eq!(blur_step(7.0, 1.0), 2.625);
        assert_eq!(blur_step(3.0, 2.0), 2.25);
        assert_eq!(BLUR_SUPPORT_SIGMAS, 3.0);
    }
}

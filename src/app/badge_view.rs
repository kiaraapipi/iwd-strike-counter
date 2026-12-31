use super::*;

fn badge_ease(animation: f32) -> f32 {
    let opacity = animation.clamp(0.0, 1.0);
    1.0 - (1.0 - opacity).powi(3)
}

pub(super) fn paint_badge(
    ui: &mut egui::Ui,
    rect: Rect,
    texture: &egui::TextureHandle,
    animation: f32,
) {
    let eased = badge_ease(animation);
    if eased <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let animated_rect = Rect::from_center_size(
        rect.center() + Vec2::new(0.0, 7.0 * (1.0 - eased)),
        rect.size() * (0.97 + 0.03 * eased),
    );
    ui.painter().image(
        texture.id(),
        animated_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        WHITE.gamma_multiply(eased),
    );
}

pub(super) fn normal_badge_name_preferred_font_size(badge_rect: Rect) -> Option<f32> {
    let size_ratio = (badge_rect.width() / NORMAL_BADGE_SIZE).clamp(0.0, 1.0);
    // Pendant la transition depuis Compact, ne pas afficher un grand nom
    // à côté d’un badge encore minuscule. La taille finale reste bien 14 px.
    if size_ratio < 0.25 {
        return None;
    }
    Some(lerp(
        NORMAL_BADGE_NAME_MIN_FONT_SIZE,
        NORMAL_BADGE_NAME_FONT_SIZE,
        size_ratio,
    ))
}

pub(super) fn paint_badge_name(
    ui: &mut egui::Ui,
    main_rect: Rect,
    badge_rect: Rect,
    badge: &Badge,
    animation: f32,
) {
    let eased = badge_ease(animation);
    let name_rect = normal_badge_name_rect(main_rect, badge_rect);
    let max_width = name_rect.width();
    let Some(preferred_size) = normal_badge_name_preferred_font_size(badge_rect) else {
        return;
    };
    if eased <= 0.0 || max_width <= 0.0 || name_rect.height() <= 0.0 {
        return;
    }
    let font_size = fit_font_size_with_min(
        max_width,
        preferred_size,
        NORMAL_BADGE_NAME_MIN_FONT_SIZE,
        |size| measure_text(ui, badge.name, size, 800, -0.02).x,
    );
    let color = match badge.rarity {
        BadgeRarity::Classic | BadgeRarity::UltraCollector => WHITE,
        BadgeRarity::Ultimate => PINK_LIGHT,
    };
    paint_text(
        ui,
        Pos2::new(name_rect.left(), name_rect.bottom()),
        egui::Align2::LEFT_BOTTOM,
        badge.name,
        font_size,
        800,
        color.gamma_multiply(eased),
        -0.02,
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HaloStyle {
    pub(super) color: Color32,
    pub(super) radius: f32,
    pub(super) strength: f32,
    pub(super) border_strength: f32,
    pub(super) drift: f32,
    pub(super) pulse: f32,
    pub(super) speed: f32,
    pub(super) phase_offset: f32,
}

pub(super) fn halo_style(badge: &Badge) -> Option<HaloStyle> {
    match badge.rarity {
        BadgeRarity::Classic => None,
        BadgeRarity::UltraCollector => {
            // Hyoe (rang 12) est le plus discret ; chaque rang suivant
            // augmente clairement le rayon, le cœur et le bord du halo.
            let level = f32::from(badge.rank.saturating_sub(12).min(6));
            Some(HaloStyle {
                color: WHITE,
                radius: 160.0 + 8.0 * level,
                strength: 0.14 + 0.035 * level,
                border_strength: 0.34 + 0.035 * level,
                drift: 2.0 + 0.35 * level,
                pulse: 0.08 + 0.01 * level,
                speed: 0.42 + 0.035 * level,
                phase_offset: level * 0.37,
            })
        }
        BadgeRarity::Ultimate => Some(HaloStyle {
            color: PINK,
            radius: 320.0,
            strength: 0.98,
            border_strength: 0.98,
            drift: 5.0,
            pulse: 0.10,
            speed: 0.72,
            phase_offset: 0.0,
        }),
    }
}

pub(super) fn halo_motion(style: HaloStyle, now: f64) -> (Vec2, f32) {
    let phase = now as f32 * style.speed * std::f32::consts::TAU + style.phase_offset;
    let offset = Vec2::new(
        phase.sin() * style.drift,
        (phase * 0.83 + 1.4).cos() * style.drift * 0.65,
    );
    let pulse = 1.0 + (phase * 1.37 + 0.6).sin() * style.pulse;
    (offset, pulse)
}

pub(super) fn paint_badge_halo(
    ui: &mut egui::Ui,
    main_rect: Rect,
    rounding: Rounding,
    badge_rect: Rect,
    badge: &Badge,
    now: f64,
    animation: f32,
) {
    let Some(style) = halo_style(badge) else {
        return;
    };
    let eased = badge_ease(animation);
    if eased <= 0.0 || main_rect.width() <= 0.0 || main_rect.height() <= 0.0 {
        return;
    }
    let (drift, pulse) = halo_motion(style, now);
    let center = badge_rect.center() + drift;
    let radius = style.radius * pulse;
    let strength = (style.strength * pulse).clamp(0.0, 1.0);
    let points = rounded_rect_points(main_rect, rounding, 0.0);
    paint_gradient_points_around(ui.painter(), &points, center, |point| {
        let falloff = (1.0 - point.distance(center) / radius).clamp(0.0, 1.0);
        style
            .color
            .gamma_multiply((strength * falloff * falloff * eased).clamp(0.0, 1.0))
    });

    // Le cœur Ultime ajoute une seconde lumière rose clair, très lumineuse,
    // sans modifier les PNG ni les dimensions de la fenêtre.
    if matches!(badge.rarity, BadgeRarity::Ultimate) {
        paint_gradient_points_around(ui.painter(), &points, center, |point| {
            let falloff = (1.0 - point.distance(center) / (radius * 0.72)).clamp(0.0, 1.0);
            PINK_LIGHT.gamma_multiply((0.42 * pulse * falloff * falloff * eased).clamp(0.0, 1.0))
        });
    }

    let border_color = if matches!(badge.rarity, BadgeRarity::Ultimate) {
        PINK_LIGHT
    } else {
        style.color
    };
    let border_alpha = (style.border_strength * pulse * eased).clamp(0.0, 1.0);
    ui.painter().add(egui::Shape::Path(egui::epaint::PathShape {
        points,
        closed: true,
        fill: Color32::TRANSPARENT,
        stroke: Stroke::new(
            if matches!(badge.rarity, BadgeRarity::Ultimate) {
                2.0_f32
            } else {
                1.0_f32
            },
            border_color.gamma_multiply(border_alpha),
        ),
    }));
}

pub(super) fn rounded_rect_points(rect: Rect, rounding: Rounding, angle: f32) -> Vec<Pos2> {
    let maximum_radius = rect.width().min(rect.height()) * 0.5;
    let radii = [
        rounding.nw.clamp(0.0, maximum_radius),
        rounding.ne.clamp(0.0, maximum_radius),
        rounding.se.clamp(0.0, maximum_radius),
        rounding.sw.clamp(0.0, maximum_radius),
    ];
    let corners = [
        (
            Pos2::new(rect.left() + radii[0], rect.top() + radii[0]),
            radii[0],
            180.0,
        ),
        (
            Pos2::new(rect.right() - radii[1], rect.top() + radii[1]),
            radii[1],
            270.0,
        ),
        (
            Pos2::new(rect.right() - radii[2], rect.bottom() - radii[2]),
            radii[2],
            0.0,
        ),
        (
            Pos2::new(rect.left() + radii[3], rect.bottom() - radii[3]),
            radii[3],
            90.0,
        ),
    ];
    let mut points = Vec::with_capacity(28);
    for (center, radius, start_angle) in corners {
        if radius <= 0.01 {
            points.push(center);
            continue;
        }
        for step in 0..=6 {
            let angle = (start_angle + 90.0 * step as f32 / 6.0).to_radians();
            points.push(polar(center, radius, angle));
        }
    }
    if angle != 0.0 {
        let cosine = angle.cos();
        let sine = angle.sin();
        for point in &mut points {
            let offset = *point - rect.center();
            *point = rect.center()
                + Vec2::new(
                    offset.x * cosine - offset.y * sine,
                    offset.x * sine + offset.y * cosine,
                );
        }
    }
    points
}

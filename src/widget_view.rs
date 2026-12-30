//! Composants natifs de la bande du widget V2 et du total adaptatif.
//!
//! Le câblage dans `ClickerApp` reste au lot 5. Ces vues ne simulent aucun clic
//! et ne déduisent aucun badge possédé du seul total V1.

use crate::{
    badges::BadgeTextures,
    core::BADGES,
    panel::{PanelKind, EYES, HAIR, LIPS, PINK, STITCH, WHITE},
};
use eframe::egui::{self, Align, Color32, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetMode {
    Compact,
    Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetElement {
    Logo,
    Bag,
    FlexibleSpace,
    Rank,
    Trophy,
    Gear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlVisibility {
    pub bag: bool,
    pub rank: bool,
    pub trophy: bool,
    pub gear: bool,
}

pub const fn control_visibility(mode: WidgetMode, inventory_non_empty: bool) -> ControlVisibility {
    let normal = matches!(mode, WidgetMode::Normal);
    ControlVisibility {
        bag: normal && inventory_non_empty,
        rank: true,
        trophy: normal,
        gear: true,
    }
}

pub fn normal_control_order(inventory_non_empty: bool) -> Vec<WidgetElement> {
    let mut elements = vec![WidgetElement::Logo];
    if inventory_non_empty {
        elements.push(WidgetElement::Bag);
    }
    elements.extend([
        WidgetElement::FlexibleSpace,
        WidgetElement::Rank,
        WidgetElement::Trophy,
        WidgetElement::Gear,
    ]);
    elements
}

pub const fn compact_control_order() -> [WidgetElement; 2] {
    [WidgetElement::Rank, WidgetElement::Gear]
}

#[derive(Debug, Clone, Copy)]
pub struct WidgetControls {
    pub mode: WidgetMode,
    pub inventory_non_empty: bool,
    pub self_rank: usize,
    pub participant_count: usize,
    pub open_panel: Option<PanelKind>,
}

/// Estimation de la maquette validée, bornée pour préserver le total jusqu'à
/// `u64::MAX`. Le rendu réel reste à comparer interactivement aux DPI cibles.
pub fn adaptive_total_font_size(
    formatted_total: &str,
    mode: WidgetMode,
    badge_present: bool,
) -> f32 {
    let characters = formatted_total.chars().count().max(1) as f32;
    let (available, minimum, maximum) = match (mode, badge_present) {
        (WidgetMode::Normal, true) => (190.0, 10.0, 52.0),
        (WidgetMode::Normal, false) => (320.0, 10.0, 52.0),
        (WidgetMode::Compact, true) => (78.0, 8.0, 28.0),
        (WidgetMode::Compact, false) => (150.0, 8.0, 28.0),
    };
    (available / (characters * 0.62))
        .floor()
        .clamp(minimum, maximum)
}

fn paint_polyline(painter: &egui::Painter, points: &[Pos2], stroke: Stroke) {
    for pair in points.windows(2) {
        painter.line_segment([pair[0], pair[1]], stroke);
    }
}

fn chest_body_rect(rect: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(
            rect.left() + rect.width() * 0.14,
            rect.top() + rect.height() * 0.47,
        ),
        Pos2::new(
            rect.right() - rect.width() * 0.14,
            rect.bottom() - rect.height() * 0.14,
        ),
    )
}

fn chest_lid_points(rect: Rect) -> [Pos2; 17] {
    let body = chest_body_rect(rect);
    let radius_x = body.width() * 0.5;
    let radius_y = rect.height() * 0.32;
    std::array::from_fn(|index| {
        let angle = std::f32::consts::PI - index as f32 * std::f32::consts::PI / 16.0;
        Pos2::new(
            rect.center().x + radius_x * angle.cos(),
            body.top() - radius_y * angle.sin(),
        )
    })
}

fn chest_lock_rect(rect: Rect) -> Rect {
    let body = chest_body_rect(rect);
    Rect::from_center_size(
        Pos2::new(rect.center().x, body.top()),
        Vec2::new(rect.width() * 0.20, rect.height() * 0.24),
    )
}

fn chest_star_points(rect: Rect) -> [Pos2; 10] {
    let body = chest_body_rect(rect);
    let center = Pos2::new(rect.center().x, body.bottom() - rect.height() * 0.14);
    let outer_radius = rect.width() * 0.12;
    std::array::from_fn(|index| {
        let angle = -std::f32::consts::FRAC_PI_2 + index as f32 * std::f32::consts::PI / 5.0;
        let radius = if index % 2 == 0 {
            outer_radius
        } else {
            outer_radius * 0.45
        };
        center + Vec2::new(angle.cos(), angle.sin()) * radius
    })
}

fn paint_chest(ui: &mut egui::Ui, rect: Rect, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.6_f32, color);
    let detail = Stroke::new(1.15_f32, color);
    let body = chest_body_rect(rect);

    painter.rect_filled(body, Rounding::same(1.5), color.gamma_multiply(0.14));
    painter.rect_stroke(body, Rounding::same(1.5), stroke);
    painter.add(egui::Shape::Path(egui::epaint::PathShape {
        points: chest_lid_points(rect).to_vec(),
        closed: true,
        fill: color.gamma_multiply(0.10),
        stroke,
    }));

    // Un seul renfort de chaque côté reste lisible à 34 px.
    for x in [
        body.left() + body.width() * 0.22,
        body.right() - body.width() * 0.22,
    ] {
        painter.line_segment(
            [
                Pos2::new(x, body.top() + 3.0),
                Pos2::new(x, body.bottom() - 2.0),
            ],
            detail,
        );
    }

    painter.add(egui::Shape::Path(egui::epaint::PathShape {
        points: chest_star_points(rect).to_vec(),
        closed: true,
        fill: HAIR,
        stroke: Stroke::new(0.5_f32, HAIR),
    }));

    // Le verrou chevauche la charnière, avec une clé sombre sur plaque claire.
    let lock = chest_lock_rect(rect);
    painter.rect_filled(lock, Rounding::same(1.4), color);
    let lock_inner = Rect::from_min_max(
        Pos2::new(lock.left() + 1.2, lock.top() + 1.2),
        Pos2::new(lock.right() - 1.2, lock.bottom() - 1.2),
    );
    painter.rect_filled(lock_inner, Rounding::same(0.8), HAIR);
    let keyhole = Pos2::new(lock.center().x, lock.top() + 3.0);
    painter.circle_filled(keyhole, 1.2, STITCH);
    painter.line_segment(
        [
            keyhole + Vec2::new(0.0, 0.8),
            Pos2::new(keyhole.x, lock.bottom() - 1.4),
        ],
        Stroke::new(1.8_f32, STITCH),
    );
}

fn paint_trophy(ui: &mut egui::Ui, rect: Rect, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(2.0_f32, color);
    let cup = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top() + 5.0),
        Pos2::new(rect.right() - 10.0, rect.top() + 19.0),
    );
    painter.rect_stroke(cup, Rounding::same(5.0), stroke);
    painter.line_segment(
        [
            Pos2::new(rect.center().x, cup.bottom()),
            Pos2::new(rect.center().x, rect.bottom() - 7.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(rect.center().x - 8.0, rect.bottom() - 6.0),
            Pos2::new(rect.center().x + 8.0, rect.bottom() - 6.0),
        ],
        stroke,
    );
    paint_polyline(
        painter,
        &[
            Pos2::new(cup.left(), cup.top() + 4.0),
            Pos2::new(rect.left() + 5.0, cup.top() + 4.0),
            Pos2::new(rect.left() + 7.0, cup.top() + 12.0),
            Pos2::new(cup.left(), cup.top() + 13.0),
        ],
        stroke,
    );
    paint_polyline(
        painter,
        &[
            Pos2::new(cup.right(), cup.top() + 4.0),
            Pos2::new(rect.right() - 5.0, cup.top() + 4.0),
            Pos2::new(rect.right() - 7.0, cup.top() + 12.0),
            Pos2::new(cup.right(), cup.top() + 13.0),
        ],
        stroke,
    );
}

fn paint_gear(ui: &mut egui::Ui, rect: Rect, color: Color32) {
    let painter = ui.painter();
    let center = rect.center();
    for index in 0..8 {
        let angle = index as f32 * std::f32::consts::TAU / 8.0;
        let direction = Vec2::new(angle.cos(), angle.sin());
        painter.line_segment(
            [center + direction * 9.0, center + direction * 13.0],
            Stroke::new(4.0_f32, color),
        );
    }
    painter.circle_stroke(center, 8.0, Stroke::new(3.0_f32, color));
    painter.circle_filled(center, 2.5, color);
}

fn icon_button(
    ui: &mut egui::Ui,
    tooltip: &str,
    active: bool,
    paint: fn(&mut egui::Ui, Rect, Color32),
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    if active || response.hovered() {
        ui.painter().rect_filled(
            rect,
            Rounding::same(8.0),
            if active { EYES } else { STITCH },
        );
    }
    paint(ui, rect, PINK);
    let clicked = response.clicked();
    response.on_hover_text(tooltip);
    clicked
}

/// Bouton absolu pour l'intégration dans la bande validée existante. La vue
/// reste native et ne crée aucune fenêtre supplémentaire.
pub fn show_absolute_control(
    ui: &mut egui::Ui,
    rect: Rect,
    kind: PanelKind,
    active: bool,
    tooltip: &str,
) -> bool {
    let response = ui
        .interact(
            rect,
            egui::Id::new(("iwd-v2-control", kind)),
            Sense::click(),
        )
        .on_hover_text(tooltip);
    if active || response.hovered() {
        ui.painter().rect_filled(
            rect,
            Rounding::same(8.0),
            if active { EYES } else { STITCH },
        );
    }
    match kind {
        PanelKind::Settings => paint_gear(ui, rect, PINK),
        PanelKind::Ranking => paint_trophy(ui, rect, PINK),
        PanelKind::Inventory => paint_chest(ui, rect, PINK),
    }
    response.clicked()
}

/// Bande de contrôles seule. En Normal : logo, coffre conditionnel, espace,
/// rang, coupe, roue. En Compact : rang et roue uniquement.
pub fn show_controls(ui: &mut egui::Ui, controls: &WidgetControls) -> Option<PanelKind> {
    let visibility = control_visibility(controls.mode, controls.inventory_non_empty);
    let mut action = None;
    ui.horizontal(|ui| {
        if controls.mode == WidgetMode::Normal {
            ui.label(egui::RichText::new("iWD!").strong().size(20.0).color(PINK));
            if visibility.bag
                && icon_button(
                    ui,
                    "Inventaire",
                    controls.open_panel == Some(PanelKind::Inventory),
                    paint_chest,
                )
            {
                action = Some(PanelKind::Inventory);
            }
        }

        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if icon_button(
                ui,
                "Paramètres",
                controls.open_panel == Some(PanelKind::Settings),
                paint_gear,
            ) {
                action = Some(PanelKind::Settings);
            }
            if visibility.trophy
                && icon_button(
                    ui,
                    "Classement",
                    controls.open_panel == Some(PanelKind::Ranking),
                    paint_trophy,
                )
            {
                action = Some(PanelKind::Ranking);
            }
            if visibility.rank {
                let rank = if controls.participant_count == 0 {
                    "–".to_string()
                } else {
                    format!("{}/{}", controls.self_rank, controls.participant_count)
                };
                ui.label(egui::RichText::new(rank).monospace().size(11.0).color(HAIR))
                    .on_hover_text("Votre rang sur le réseau local");
            }
        });
    });
    action
}

pub struct TotalView<'a> {
    pub mode: WidgetMode,
    pub formatted_total: &'a str,
    /// Index dans `BADGES`, fourni par la projection du domaine V2.
    pub current_badge: Option<usize>,
}

/// Affiche le badge courant fourni par le domaine et le total, sans calculer
/// ni reconstituer l'inventaire dans la vue.
pub fn show_total(ui: &mut egui::Ui, textures: &BadgeTextures, view: &TotalView<'_>) {
    let font_size = adaptive_total_font_size(
        view.formatted_total,
        view.mode,
        view.current_badge.is_some(),
    );
    ui.horizontal(|ui| {
        if let Some(index) = view.current_badge {
            let size = if view.mode == WidgetMode::Compact {
                64.0
            } else {
                128.0
            };
            let texture = if view.mode == WidgetMode::Compact {
                textures.x64(index)
            } else {
                textures.x128(index)
            };
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            if let Some(texture) = texture {
                ui.painter().image(
                    texture.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(view.formatted_total)
                    .monospace()
                    .strong()
                    .size(font_size)
                    .color(WHITE),
            );
            if view.mode == WidgetMode::Normal {
                ui.label(egui::RichText::new("CLICS").size(10.0).color(LIPS));
                if let Some(badge) = view.current_badge.and_then(|index| BADGES.get(index)) {
                    ui.label(egui::RichText::new(badge.name).size(10.0).color(HAIR));
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::format_integer;

    #[test]
    fn bag_is_conditional_in_normal_and_absent_in_compact() {
        assert_eq!(
            control_visibility(WidgetMode::Normal, false),
            ControlVisibility {
                bag: false,
                rank: true,
                trophy: true,
                gear: true
            }
        );
        assert!(control_visibility(WidgetMode::Normal, true).bag);
        let compact = control_visibility(WidgetMode::Compact, true);
        assert!(!compact.bag);
        assert!(!compact.trophy);
        assert!(compact.rank);
        assert!(compact.gear);
    }

    #[test]
    fn normal_order_contains_flexible_space_and_optional_bag() {
        assert_eq!(
            normal_control_order(false),
            vec![
                WidgetElement::Logo,
                WidgetElement::FlexibleSpace,
                WidgetElement::Rank,
                WidgetElement::Trophy,
                WidgetElement::Gear
            ]
        );
        assert_eq!(
            normal_control_order(true),
            vec![
                WidgetElement::Logo,
                WidgetElement::Bag,
                WidgetElement::FlexibleSpace,
                WidgetElement::Rank,
                WidgetElement::Trophy,
                WidgetElement::Gear
            ]
        );
        assert_eq!(
            compact_control_order(),
            [WidgetElement::Rank, WidgetElement::Gear]
        );
    }

    #[test]
    fn chest_icon_keeps_dome_lock_and_star_inside_its_button() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(34.0));
        let body = chest_body_rect(rect);
        assert!(rect.contains(body.min));
        assert!(rect.contains(body.max));

        let lid = chest_lid_points(rect);
        assert_eq!(lid.len(), 17);
        assert!(lid.iter().all(|point| rect.contains(*point)));
        assert!((lid[0].y - body.top()).abs() < 0.001);
        assert!((lid[16].y - body.top()).abs() < 0.001);
        assert!(lid[8].y < body.top() - 8.0);

        let lock = chest_lock_rect(rect);
        assert!(rect.contains(lock.min));
        assert!(rect.contains(lock.max));
        assert!(lock.top() < body.top() && lock.bottom() > body.top());

        let star = chest_star_points(rect);
        assert_eq!(star.len(), 10);
        assert!(star.iter().all(|point| body.contains(*point)));
        assert!(star[0].y > lock.bottom());
    }

    #[test]
    fn total_font_is_adaptive_and_bounded() {
        assert_eq!(
            adaptive_total_font_size("0", WidgetMode::Normal, false),
            52.0
        );
        assert_eq!(
            adaptive_total_font_size("0", WidgetMode::Compact, false),
            28.0
        );
        let maximum = format_integer(u64::MAX);
        let normal = adaptive_total_font_size(&maximum, WidgetMode::Normal, true);
        let compact = adaptive_total_font_size(&maximum, WidgetMode::Compact, true);
        assert!((10.0..=52.0).contains(&normal));
        assert!((8.0..=28.0).contains(&compact));
        assert!(normal > 0.0 && compact > 0.0);
    }
}

//! Panneau Classement V2 natif, alimenté par l'instantané du registry fourni par l'IHM.

use crate::{
    net::{RankedPeer, RegistrySnapshot},
    panel::{
        format_integer, panel_frame, BRONZE, EYES, GOLD, HAIR, LIPS, MAX_PANEL_HEIGHT,
        PANEL_MARGIN, PANEL_WIDTH, PINK, SILVER, STITCH, WHITE,
    },
};
use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    time::Duration,
};

pub const ROW_PITCH: f32 = 56.0;
pub const ROW_HEIGHT: f32 = 50.0;
pub const LIST_MIN_HEIGHT: f32 = 132.0;
pub const LIST_MAX_HEIGHT: f32 = 360.0;
pub const PANEL_FIXED_HEIGHT: f32 = 170.0;
pub const REORDER_ANIMATION: Duration = Duration::from_millis(280);

const RANK_WIDTH: f32 = 40.0;
const RATE_WIDTH: f32 = 64.0;
const CLICKS_WIDTH: f32 = 72.0;
const COLUMN_GAP: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct RankingColumns {
    rank: Rect,
    pseudo: Rect,
    rate: Rect,
    clicks: Rect,
}

/// Géométrie unique pour l'en-tête et les lignes. Les largeurs sont calculées
/// depuis le bord droit afin que les nombres restent alignés quelle que soit la
/// largeur disponible, y compris lorsqu'un ascenseur est présent.
fn ranking_columns(rect: Rect) -> RankingColumns {
    let rank = Rect::from_min_max(rect.min, Pos2::new(rect.left() + RANK_WIDTH, rect.bottom()));
    let clicks = Rect::from_min_max(
        Pos2::new(rect.right() - CLICKS_WIDTH, rect.top()),
        rect.right_bottom(),
    );
    let rate = Rect::from_min_max(
        Pos2::new(clicks.left() - COLUMN_GAP - RATE_WIDTH, rect.top()),
        Pos2::new(clicks.left() - COLUMN_GAP, rect.bottom()),
    );
    let pseudo_left = rank.right() + COLUMN_GAP;
    let pseudo_right = (rate.left() - COLUMN_GAP).max(pseudo_left);
    let pseudo = Rect::from_min_max(
        Pos2::new(pseudo_left, rect.top()),
        Pos2::new(pseudo_right, rect.bottom()),
    );
    RankingColumns {
        rank,
        pseudo,
        rate,
        clicks,
    }
}

fn paint_ranking_header(ui: &mut egui::Ui, rect: Rect) {
    let columns = ranking_columns(rect);
    let painter = ui.painter();
    painter.text(
        columns.rank.center(),
        Align2::CENTER_CENTER,
        "PLACE",
        FontId::proportional(10.0),
        LIPS,
    );
    painter.text(
        Pos2::new(columns.pseudo.left(), rect.center().y),
        Align2::LEFT_CENTER,
        "PSEUDO",
        FontId::proportional(10.0),
        LIPS,
    );
    painter.text(
        columns.rate.center(),
        Align2::CENTER_CENTER,
        "CLICS/H",
        FontId::proportional(10.0),
        LIPS,
    );
    painter.text(
        columns.clicks.center(),
        Align2::CENTER_CENTER,
        "CLICS",
        FontId::proportional(10.0),
        LIPS,
    );
}

pub fn ranking_list_height(player_count: usize) -> f32 {
    (player_count as f32 * ROW_PITCH).clamp(LIST_MIN_HEIGHT, LIST_MAX_HEIGHT)
}

pub fn ranking_panel_height(player_count: usize) -> f32 {
    (PANEL_FIXED_HEIGHT + ranking_list_height(player_count)).min(MAX_PANEL_HEIGHT)
}

pub fn short_instance_suffix(instance_id: &str) -> String {
    let characters: Vec<char> = instance_id.chars().collect();
    characters
        .iter()
        .skip(characters.len().saturating_sub(4))
        .copied()
        .collect()
}

#[derive(Debug, Clone)]
struct RowAnimation {
    from: f32,
    to: f32,
    elapsed: Duration,
    appearing: bool,
    leaving: bool,
}

impl RowAnimation {
    fn progress(&self) -> f32 {
        if REORDER_ANIMATION.is_zero() {
            return 1.0;
        }
        (self.elapsed.as_secs_f64() / REORDER_ANIMATION.as_secs_f64()).clamp(0.0, 1.0) as f32
    }

    fn eased_progress(&self) -> f32 {
        let progress = self.progress();
        1.0 - (1.0 - progress).powi(3)
    }

    fn position(&self) -> f32 {
        self.from + (self.to - self.from) * self.eased_progress()
    }

    fn opacity(&self) -> f32 {
        if self.leaving {
            1.0 - self.progress()
        } else if self.appearing {
            self.progress()
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct AnimatedRankingRow {
    pub peer: RankedPeer,
    pub display_pseudo: String,
    /// Position verticale animée, en index de ligne.
    pub position: f32,
    pub opacity: f32,
    pub exiting: bool,
}

#[derive(Debug, Clone)]
struct ExitingRow {
    peer: RankedPeer,
    display_pseudo: String,
    animation: RowAnimation,
}

/// Conserve les positions par `instance_id` afin qu'un réordonnancement ne
/// réinitialise pas les lignes. Les durées sont injectées pour être testables.
#[derive(Debug, Default)]
pub struct RankingView {
    animations: HashMap<String, RowAnimation>,
    peers: HashMap<String, RankedPeer>,
    display_pseudos: HashMap<String, String>,
    exiting: HashMap<String, ExitingRow>,
}

impl RankingView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, rows: &[RankedPeer], elapsed: Duration) -> Vec<AnimatedRankingRow> {
        let mut pseudo_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for row in rows {
            *pseudo_counts.entry(row.pseudo.as_str()).or_default() += 1;
        }
        let ids: HashSet<&str> = rows.iter().map(|row| row.instance_id.as_str()).collect();

        // Une reconnexion pendant le fondu réintègre immédiatement la ligne.
        self.exiting
            .retain(|instance_id, _| !ids.contains(instance_id.as_str()));
        let disappeared: Vec<String> = self
            .peers
            .keys()
            .filter(|instance_id| !ids.contains(instance_id.as_str()))
            .cloned()
            .collect();
        for instance_id in disappeared {
            let Some(peer) = self.peers.remove(&instance_id) else {
                continue;
            };
            let display_pseudo = self
                .display_pseudos
                .remove(&instance_id)
                .unwrap_or_else(|| peer.pseudo.clone());
            if let Some(mut animation) = self.animations.remove(&instance_id) {
                let position = animation.position();
                animation.from = position;
                animation.to = position;
                animation.elapsed = Duration::ZERO;
                animation.appearing = false;
                animation.leaving = true;
                self.exiting.insert(
                    instance_id,
                    ExitingRow {
                        peer,
                        display_pseudo,
                        animation,
                    },
                );
            }
        }
        self.animations
            .retain(|instance_id, _| ids.contains(instance_id.as_str()));

        for entry in self.exiting.values_mut() {
            entry.animation.elapsed = entry
                .animation
                .elapsed
                .saturating_add(elapsed)
                .min(REORDER_ANIMATION);
        }
        self.exiting
            .retain(|_, entry| entry.animation.elapsed < REORDER_ANIMATION);

        for (index, row) in rows.iter().enumerate() {
            let target = index as f32;
            let animation = match self.animations.entry(row.instance_id.clone()) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => entry.insert(RowAnimation {
                    from: target,
                    to: target,
                    elapsed: Duration::ZERO,
                    appearing: true,
                    leaving: false,
                }),
            };
            if (animation.to - target).abs() > f32::EPSILON {
                let current = animation.position();
                animation.from = current;
                animation.to = target;
                animation.elapsed = Duration::ZERO;
            }
            animation.elapsed = animation
                .elapsed
                .saturating_add(elapsed)
                .min(REORDER_ANIMATION);
            if animation.elapsed == REORDER_ANIMATION {
                animation.appearing = false;
            }
        }

        for row in rows {
            let duplicate = pseudo_counts.get(row.pseudo.as_str()).copied().unwrap_or(0) > 1;
            let display_pseudo = if duplicate {
                format!(
                    "{} · {}",
                    row.pseudo,
                    short_instance_suffix(&row.instance_id)
                )
            } else {
                row.pseudo.clone()
            };
            self.peers.insert(row.instance_id.clone(), row.clone());
            self.display_pseudos
                .insert(row.instance_id.clone(), display_pseudo);
        }

        let mut animated: Vec<AnimatedRankingRow> = rows
            .iter()
            .map(|row| {
                let animation = &self.animations[&row.instance_id];
                AnimatedRankingRow {
                    peer: row.clone(),
                    display_pseudo: self.display_pseudos[&row.instance_id].clone(),
                    position: animation.position(),
                    opacity: animation.opacity(),
                    exiting: false,
                }
            })
            .collect();
        animated.extend(self.exiting.values().map(|entry| AnimatedRankingRow {
            peer: entry.peer.clone(),
            display_pseudo: entry.display_pseudo.clone(),
            position: entry.animation.position(),
            opacity: entry.animation.opacity(),
            exiting: true,
        }));
        animated
    }
}

pub struct RankingPanel<'a> {
    pub snapshot: &'a RegistrySnapshot,
    pub network_available: bool,
}

/// Sans réseau, seuls les compteurs locaux explicitement présents sont conservés.
pub fn visible_rows(snapshot: &RegistrySnapshot, network_available: bool) -> Vec<RankedPeer> {
    let mut rows = if network_available {
        snapshot.rows.clone()
    } else {
        snapshot
            .rows
            .iter()
            .filter(|row| row.is_self)
            .cloned()
            .collect()
    };
    // Hors ligne, la ligne locale redevient le classement local à une place :
    // il ne faut pas afficher, par exemple, un rang 2 sur un total de 1.
    for (index, row) in rows.iter_mut().enumerate() {
        row.rank = index + 1;
    }
    rows
}

fn rank_color(rank: usize) -> Color32 {
    match rank {
        1 => GOLD,
        2 => SILVER,
        3 => BRONZE,
        _ => EYES,
    }
}

fn paint_row(ui: &mut egui::Ui, rect: Rect, row: &AnimatedRankingRow) {
    let painter = ui.painter().with_clip_rect(rect);
    let opacity = row.opacity.clamp(0.0, 1.0);
    let background = if row.peer.is_self {
        PINK.gamma_multiply(0.12 * opacity)
    } else {
        STITCH.gamma_multiply(opacity)
    };
    painter.rect_filled(rect, Rounding::same(10.0), background);
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(
            1.0_f32,
            if row.peer.is_self {
                PINK.gamma_multiply(0.65 * opacity)
            } else {
                EYES.gamma_multiply(opacity)
            },
        ),
    );

    let columns = ranking_columns(rect);
    let rank_center = columns.rank.center();
    painter.circle_filled(
        rank_center,
        14.0,
        rank_color(row.peer.rank).gamma_multiply(opacity),
    );
    let rank_text_color = if row.peer.rank <= 3 { STITCH } else { HAIR };
    painter.text(
        rank_center,
        Align2::CENTER_CENTER,
        row.peer.rank.to_string(),
        FontId::proportional(13.0),
        rank_text_color.gamma_multiply(opacity),
    );

    let pseudo_painter = ui.painter().with_clip_rect(columns.pseudo);
    pseudo_painter.text(
        Pos2::new(columns.pseudo.left(), rect.center().y),
        Align2::LEFT_CENTER,
        &row.display_pseudo,
        FontId::proportional(if row.peer.is_self { 13.0 } else { 12.0 }),
        WHITE.gamma_multiply(opacity),
    );
    if row.peer.is_self && columns.pseudo.width() > 54.0 {
        pseudo_painter.text(
            Pos2::new(columns.pseudo.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            "VOUS",
            FontId::proportional(8.0),
            PINK.gamma_multiply(opacity),
        );
    }
    painter.text(
        columns.rate.center(),
        Align2::CENTER_CENTER,
        format_integer(row.peer.clicks_per_hour),
        FontId::monospace(12.0),
        HAIR.gamma_multiply(opacity),
    );
    painter.text(
        columns.clicks.center(),
        Align2::CENTER_CENTER,
        format_integer(row.peer.clicks),
        FontId::monospace(13.0),
        WHITE.gamma_multiply(opacity),
    );
}

/// Dessine le panneau dans le layout parent. Le caller fournit le `Duration`
/// écoulé et conserve ce composant entre les frames pour animer les réordres.
pub fn show(
    ui: &mut egui::Ui,
    view: &mut RankingView,
    panel: &RankingPanel<'_>,
    elapsed: Duration,
    side: crate::panel::PanelSide,
) {
    let rows = visible_rows(panel.snapshot, panel.network_available);
    let list_height = ranking_list_height(rows.len());
    let panel_height = ranking_panel_height(rows.len());
    panel_frame(false, side).show(ui, |ui| {
        ui.set_width(PANEL_WIDTH - 2.0 * PANEL_MARGIN);
        ui.set_min_height(panel_height - 2.0 * PANEL_MARGIN);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("CLASSEMENT").strong().size(14.0).color(PINK));
        });
        let subtitle = if panel.network_available {
            format!(
                "{} geek{} sur le réseau local",
                rows.len(),
                if rows.len() > 1 { "s" } else { "" }
            )
        } else {
            "Réseau indisponible : classement local".to_string()
        };
        ui.label(egui::RichText::new(subtitle).size(11.0).color(HAIR));
        ui.add_space(6.0);

        // L'en-tête est peint après la liste avec la largeur réelle de son
        // contenu : il reste aligné même si la barre de défilement apparaît.
        let header_width = ui.available_width();
        let (header_rect, _) = ui.allocate_exact_size(
            Vec2::new(header_width, 18.0),
            Sense::hover(),
        );
        ui.add_space(6.0);
        let scroll_output = egui::ScrollArea::vertical()
            .id_source(Id::new("iwd-v2-ranking-scroll"))
            .max_height(list_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let animated = view.update(&rows, elapsed);
                let width = ui.available_width();
                let content_height = animated
                    .iter()
                    .fold((rows.len() as f32 * ROW_PITCH).max(ROW_PITCH), |height, row| {
                        height.max((row.position + 1.0) * ROW_PITCH)
                    });
                let (content_rect, _) = ui.allocate_exact_size(
                    Vec2::new(width, content_height),
                    Sense::hover(),
                );
                let animating = animated.iter().enumerate().any(|(index, row)| {
                    row.exiting
                        || row.opacity < 1.0
                        || (row.position - index as f32).abs() > f32::EPSILON
                });
                for row in &animated {
                    let y = content_rect.top() + row.position * ROW_PITCH;
                    let rect = Rect::from_min_size(
                        Pos2::new(content_rect.left(), y),
                        Vec2::new(width, ROW_HEIGHT),
                    );
                    paint_row(ui, rect, row);
                }
                if animating {
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
            });
        let aligned_header_rect = Rect::from_min_max(
            Pos2::new(scroll_output.inner_rect.left(), header_rect.top()),
            Pos2::new(scroll_output.inner_rect.right(), header_rect.bottom()),
        );
        paint_ranking_header(ui, aligned_header_rect);

        ui.add_space(8.0);
        if !panel.snapshot.incompatible.is_empty() && panel.network_available {
            let count = panel.snapshot.incompatible.len();
            ui.label(
                egui::RichText::new(format!(
                    "{count} compteur{} incompatible{} masqué{}",
                    if count > 1 { "s" } else { "" },
                    if count > 1 { "s" } else { "" },
                    if count > 1 { "s" } else { "" }
                ))
                .size(10.0)
                .color(LIPS),
            );
            let versions = panel
                .snapshot
                .incompatible
                .iter()
                .map(|peer| format!("{} : v{}", peer.pseudo, peer.protocol_version))
                .collect::<Vec<_>>()
                .join(", ");
            ui.label(egui::RichText::new(format!("Versions : {versions}")).size(10.0).color(LIPS));
        }
        if panel.snapshot.pending > 0 && panel.network_available {
            ui.label(
                egui::RichText::new(format!(
                    "{} pair{} en attente d'un premier état V2 valide",
                    panel.snapshot.pending,
                    if panel.snapshot.pending > 1 { "s" } else { "" }
                ))
                .size(10.0)
                .color(LIPS),
            );
        }
        ui.label(
            egui::RichText::new(
                "Tri par total décroissant, départage stable par identifiant. Les badges sont dans l’Inventaire.",
            )
            .size(10.0)
            .color(LIPS),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::IncompatiblePeer;

    fn row(id: &str, pseudo: &str, clicks: u64, rank: usize, is_self: bool) -> RankedPeer {
        RankedPeer {
            instance_id: id.to_string(),
            pseudo: pseudo.to_string(),
            clicks,
            clicks_per_hour: 7,
            rank,
            is_self,
        }
    }

    fn snapshot(rows: Vec<RankedPeer>) -> RegistrySnapshot {
        RegistrySnapshot {
            rows,
            pending: 0,
            incompatible: Vec::<IncompatiblePeer>::new(),
        }
    }

    #[test]
    fn list_and_panel_heights_follow_the_validated_geometry() {
        assert_eq!(ranking_list_height(0), 132.0);
        assert_eq!(ranking_list_height(1), 132.0);
        assert_eq!(ranking_list_height(3), 168.0);
        assert_eq!(ranking_list_height(7), 360.0);
        assert_eq!(ranking_list_height(100), 360.0);
        assert_eq!(ranking_panel_height(1), 302.0);
        assert_eq!(ranking_panel_height(100), 530.0);
    }

    #[test]
    fn header_and_rows_share_the_same_column_geometry() {
        let row_rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(328.0, 50.0));
        let header_rect = Rect::from_min_size(Pos2::new(10.0, 0.0), Vec2::new(328.0, 18.0));
        let row = ranking_columns(row_rect);
        let header = ranking_columns(header_rect);

        assert_eq!(header.rank.left(), row.rank.left());
        assert_eq!(header.rank.right(), row.rank.right());
        assert_eq!(header.pseudo.left(), row.pseudo.left());
        assert_eq!(header.pseudo.right(), row.pseudo.right());
        assert_eq!(header.rate.left(), row.rate.left());
        assert_eq!(header.rate.right(), row.rate.right());
        assert_eq!(header.clicks.left(), row.clicks.left());
        assert_eq!(header.clicks.right(), row.clicks.right());
        assert_eq!(row.rank.right() + COLUMN_GAP, row.pseudo.left());
        assert_eq!(row.pseudo.right() + COLUMN_GAP, row.rate.left());
        assert_eq!(row.rate.right() + COLUMN_GAP, row.clicks.left());
        assert_eq!(row.clicks.right(), row_rect.right());
        assert_eq!(row.rank.center().x, row_rect.left() + RANK_WIDTH * 0.5);
    }

    #[test]
    fn duplicate_pseudos_get_the_last_four_instance_id_characters() {
        let mut view = RankingView::new();
        let rows = vec![
            row("peer-abcd", "Alice", 10, 1, false),
            row("self-wxyz", "Alice", 5, 2, true),
            row("peer-unique", "Bob", 2, 3, false),
        ];
        let animated = view.update(&rows, REORDER_ANIMATION);
        assert_eq!(animated[0].display_pseudo, "Alice · abcd");
        assert_eq!(animated[1].display_pseudo, "Alice · wxyz");
        assert_eq!(animated[2].display_pseudo, "Bob");
        assert_eq!(short_instance_suffix("é-abcd"), "abcd");
        assert_eq!(short_instance_suffix("ab"), "ab");
    }

    #[test]
    fn reorder_animates_positions_by_stable_instance_id() {
        let first = row("a", "Alice", 10, 1, false);
        let second = row("b", "Bob", 5, 2, false);
        let mut view = RankingView::new();
        view.update(&[first.clone(), second.clone()], REORDER_ANIMATION);

        let reordered = [second.clone(), first.clone()];
        let start = view.update(&reordered, Duration::ZERO);
        assert_eq!(start[0].peer.instance_id, "b");
        assert_eq!(start[0].position, 1.0);
        assert_eq!(start[1].position, 0.0);
        let middle = view.update(&reordered, Duration::from_millis(140));
        assert!(middle[0].position > 0.0 && middle[0].position < 1.0);
        let end = view.update(&reordered, REORDER_ANIMATION);
        assert_eq!(end[0].position, 0.0);
        assert_eq!(end[1].position, 1.0);
    }

    #[test]
    fn offline_view_keeps_only_explicit_local_rows() {
        let snapshot = snapshot(vec![
            row("peer", "Pair", 100, 1, false),
            row("self", "Moi", 2, 2, true),
        ]);
        let online = visible_rows(&snapshot, true);
        let offline = visible_rows(&snapshot, false);
        assert_eq!(online.len(), 2);
        assert_eq!(offline.len(), 1);
        assert_eq!(offline[0].instance_id, "self");
        assert_eq!(offline[0].rank, 1);
    }

    #[test]
    fn removed_peers_fade_then_leave_animation_entries() {
        let mut view = RankingView::new();
        let first = row("a", "Alice", 10, 1, false);
        let second = row("b", "Bob", 5, 2, false);
        view.update(&[first.clone(), second.clone()], REORDER_ANIMATION);
        view.update(std::slice::from_ref(&first), Duration::ZERO);
        assert_eq!(view.animations.len(), 1);
        assert!(view.animations.contains_key("a"));
        assert_eq!(view.exiting.len(), 1);

        let middle = view.update(std::slice::from_ref(&first), Duration::from_millis(140));
        assert!(middle
            .iter()
            .any(|row| { row.exiting && row.opacity > 0.0 && row.opacity < 1.0 }));
        let end = view.update(&[first], REORDER_ANIMATION);
        assert!(view.exiting.is_empty());
        assert!(!end.iter().any(|row| row.exiting));
    }
}

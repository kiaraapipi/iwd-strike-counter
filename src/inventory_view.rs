//! Inventaire V2 natif : badges possédés, grille et détail interne.
//!
//! Les objets génériques restent dans le domaine pour la V3, mais ne sont pas
//! affichés en V2. Aucun badge non possédé n'est créé à partir du total de clics.

use crate::{
    badges::BadgeTextures,
    core::BADGES,
    inventory::{
        InventorySection, InventorySnapshot, ItemCategory, ItemKind, ItemOrigin, ItemState,
    },
    panel::{
        panel_frame, PanelState, EYES, HAIR, MAX_PANEL_HEIGHT, PANEL_MARGIN, PANEL_WIDTH, PINK,
        WHITE,
    },
};
use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Sense, Vec2};
use std::collections::HashSet;

pub const GRID_COLUMNS: usize = 4;
pub const BADGE_CELL_SIZE: f32 = 64.0;
pub const GRID_GAP: f32 = 12.0;
pub const DETAIL_BADGE_SIZE: f32 = 128.0;
pub const INVENTORY_MIN_HEIGHT: f32 = 220.0;
pub const INVENTORY_DETAIL_MIN_HEIGHT: f32 = 430.0;
const PANEL_CHROME_HEIGHT: f32 = 150.0;

pub const BADGE_DESCRIPTIONS: [&str; 19] = [
    "La pince de désamorçage est un symbole majeur d’iWD. Elle représente le refus de la défaite et le combat jusqu’au bout : nous volons la victoire aux ennemis.\n\nNos innombrables parties de Counter-Strike en sont les témoins !",
    "Les mitaines sont des équipements tactiques incontournables pour une meilleure prise en main des armes.",
    "Les bottes tactiques permettent de botter les fesses aux méchants.",
    "Le béret représente le côté martial du clan, souvent associé à l’application de la loi et des peines.",
    "Le gilet est le meilleur moyen d’assurer sa survie en cas d’intervention sur un point.",
    "Le meilleur moyen d’humilier les méchants reste la Stabba. Les scrubs ont dû casser plus d’un clavier grâce à elle.",
    "Cette épée légendaire nous a servi plus d’une fois pour catapulter notre progression après un reroll sur Siptha.",
    "Cette arme iconique des armées françaises est un des symboles majeurs d’iWD. Présente dans Counter-Strike et APB, elle fut affichée pendant un nombre incalculable d’heures sur les écrans de nos compagnons.",
    "Quel sort peut-il mieux représenter i Will Deny ? Maintes fois utilisé en mode Honneur dans Baldur’s Gate, ce pouvoir est celui qui peut mener à la victoire.",
    "Le fameux point d’exclamation par lequel tout a commencé : il représente le Deny, dans Dota 2, jeu qui a été le témoin de la fondation d’I Will Deny.",
    "Jeune avatar du groupe rendu possible par l’IA, Delicia a pourtant été une idée qui a germé plusieurs années avant sa génération.",
    "Toute la malice présente dans ce sourire et ce regard est l’ADN du groupe. Sa référence au sein des discussions remonte à plusieurs décennies, dans les années 2000. Sa réelle origine est un jeu de golf coréen, PangYa, auquel le vénérable Nyamor et le vénérable Software s’adonnaient au collège.",
    "Pilier du clan par son dévouement au gaming, OgolumO a.k.a. Marace a démarré le jeu vidéo dans sa petite chambre d’enfance, où ses parents débranchaient l’Ethernet lorsqu’il manifestait un peu trop son humeur pendant la nuit.\n\nIl est l’auteur de la citation désormais mondialement célèbre « Porc un jour, Porc toujours », prononcée dans une situation réelle de porage, après une nuit blanche en LAN chez Nyamor, alors qu’il devait se rendre au travail quelques heures plus tard.",
    "Autrefois très actif dans le monde de Counter-Strike avec le reste de l’équipe, Ordo est un membre éminent d’I Will Deny et grand mécène grâce à l’organisation de plusieurs LAN chez lui. Aujourd’hui, bien plus tourné vers World of Warships, son mécénat ne s’interrompt jamais pour les soirées pizza, bière et Nicolas Cage.",
    "Garboush est toujours là pour se vider la cervelle et se perdre dans un jeu vidéo. Son nom complet est Gerbimax. Il est connu pour avoir fait des parties de CS sans un seul kill, là où certains auraient dit « inutile d’insister ».\n\nSa bière préférée est, je crois, la Chouffe. Il est d’ailleurs souvent partant pour boire.\n\nLui aussi est un membre intemporel d’iWD.",
    "Membre très actif au sein d’I Will Deny, Milamber est toujours partant pour une nouvelle aventure, même à l’autre bout du monde. Il est impossible de s’ennuyer à ses côtés. Très expérimenté dans les parties de Baldur’s Gate, il a su… perdre deux runs en mode Honneur, jusque-là. Bon, il n’était pas seul.",
    "Le Master Guardian Zukkun est le chef de la diplomatie du clan. Il sait trouver les actions à mener pour léser au mieux les adversaires, de la manière la plus dégoûtante possible. Il est maître dans la culture de la rage. Il vaut mieux l’avoir comme ami plutôt que comme ennemi.\n\nIl est l’auteur du célèbre vers : « Si un jour je suis casé genre que je porc plus, venez chez moi en voiture et callez-moi une balle dans la tête ». Il a l’âme d’un poète.",
    "Faut-il présenter Nyarace ? Grand leader du groupe depuis sa création avec Software, le porage coule dans ses veines, comme à tous ceux qui font partie du clan.\n\nSa signature move est la robe de chambre au nouvel an.",
    "Vestra ira, nostra voluptas.",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedBadge {
    /// Index dans `BADGES` et dans les deux collections de textures.
    pub badge_index: usize,
    pub instance_id: String,
    pub acquired_sequence: u64,
}

/// Sélectionne uniquement les instances de badges valides, dans leur ordre
/// d'acquisition. Les définitions inconnues ou incohérentes sont ignorées par
/// l'IHM ; le repository du lot 2 continue de les refuser au chargement.
pub fn owned_badges(snapshot: &InventorySnapshot) -> Vec<OwnedBadge> {
    let mut items = snapshot.items.iter().collect::<Vec<_>>();
    items.sort_by_key(|item| item.acquired_sequence);
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter_map(|item| {
            if item.category != ItemCategory::Badge
                || item.section != InventorySection::Badges
                || item.origin != ItemOrigin::BadgeThreshold
                || item.state != ItemState::Owned
                || item.quantity != 1
            {
                return None;
            }
            let definition = snapshot
                .definitions
                .iter()
                .find(|definition| definition.definition_id == item.definition_id)?;
            if definition.category != ItemCategory::Badge || !definition.unique {
                return None;
            }
            let ItemKind::Badge { rank, threshold } = &definition.kind else {
                return None;
            };
            let rank = *rank;
            let threshold = *threshold;
            let badge_index = usize::from(rank.checked_sub(1)?);
            let badge = BADGES.get(badge_index)?;
            if badge.rank != rank
                || badge.threshold != threshold
                || definition.name != badge.name
                || definition.definition_id != format!("badge.v2.{rank:02}")
                || item.instance_id != format!("badge-instance.v2.{rank:02}")
                || !seen.insert(badge_index)
            {
                return None;
            }
            Some(OwnedBadge {
                badge_index,
                instance_id: item.instance_id.clone(),
                acquired_sequence: item.acquired_sequence,
            })
        })
        .collect()
}

pub fn grid_row_count(item_count: usize) -> usize {
    item_count.div_ceil(GRID_COLUMNS)
}

pub fn grid_height(item_count: usize) -> f32 {
    let rows = grid_row_count(item_count);
    if rows == 0 {
        0.0
    } else {
        rows as f32 * BADGE_CELL_SIZE + (rows - 1) as f32 * GRID_GAP
    }
}

pub fn inventory_base_height(item_count: usize) -> f32 {
    (PANEL_CHROME_HEIGHT + grid_height(item_count)).clamp(INVENTORY_MIN_HEIGHT, MAX_PANEL_HEIGHT)
}

pub fn inventory_panel_height(item_count: usize, detail_open: bool) -> f32 {
    let base = inventory_base_height(item_count);
    if detail_open {
        base.clamp(INVENTORY_DETAIL_MIN_HEIGHT, MAX_PANEL_HEIGHT)
    } else {
        base
    }
}

pub fn grid_row_width(item_count_in_row: usize) -> f32 {
    if item_count_in_row == 0 {
        0.0
    } else {
        item_count_in_row as f32 * BADGE_CELL_SIZE + (item_count_in_row - 1) as f32 * GRID_GAP
    }
}

/// Décalage horizontal de centrage, sans aucune contribution à la hauteur.
fn grid_row_horizontal_offset(available_width: f32, item_count_in_row: usize) -> f32 {
    ((available_width - grid_row_width(item_count_in_row)) * 0.5).max(0.0)
}

/// Offset dans une rangée complète de quatre colonnes.
#[allow(dead_code)] // Aide géométrique conservée pour les recettes de la grille.
pub fn grid_cell_offset(item_index: usize) -> Vec2 {
    let column = item_index % GRID_COLUMNS;
    let row = item_index / GRID_COLUMNS;
    Vec2::new(
        column as f32 * (BADGE_CELL_SIZE + GRID_GAP),
        row as f32 * (BADGE_CELL_SIZE + GRID_GAP),
    )
}

#[derive(Debug, Default)]
pub struct InventoryView;

impl InventoryView {
    pub fn new() -> Self {
        Self
    }
}

fn paint_texture(
    ui: &mut egui::Ui,
    texture: Option<&egui::TextureHandle>,
    size: f32,
    sense: Sense,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    if let Some(texture) = texture {
        ui.painter().image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter().rect_filled(rect, Rounding::same(8.0), EYES);
        ui.painter()
            .rect_stroke(rect, Rounding::same(8.0), egui::Stroke::new(1.0_f32, PINK));
    }
    response
}

fn show_detail(
    ui: &mut egui::Ui,
    panel_state: &mut PanelState,
    textures: &BadgeTextures,
    entries: &[OwnedBadge],
    panel_height: f32,
) {
    let Some(selected) = panel_state.badge_detail() else {
        return;
    };
    let Some(entry) = entries.iter().find(|entry| entry.badge_index == selected) else {
        panel_state.set_badge_detail(None);
        return;
    };
    let badge = &BADGES[entry.badge_index];
    let background = ui.interact(
        ui.max_rect(),
        ui.id().with("iwd-v2-badge-detail-background"),
        Sense::click(),
    );
    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
    let mut close = escape || background.clicked();

    ui.vertical_centered(|ui| {
        paint_texture(
            ui,
            textures.x128(entry.badge_index),
            DETAIL_BADGE_SIZE,
            Sense::hover(),
        );
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(badge.name)
                .strong()
                .size(19.0)
                .color(WHITE),
        );
        ui.add_space(8.0);
        let description_height = (panel_height - DETAIL_BADGE_SIZE - 190.0).clamp(54.0, 360.0);
        egui::ScrollArea::vertical()
            .id_source(ui.id().with("iwd-v2-badge-description-scroll"))
            .max_height(description_height)
            .show(ui, |ui| {
                ui.set_width(PANEL_WIDTH - 2.0 * PANEL_MARGIN - 8.0);
                ui.label(
                    egui::RichText::new(BADGE_DESCRIPTIONS[entry.badge_index])
                        .size(12.0)
                        .color(HAIR),
                );
            });
        ui.add_space(12.0);
        if ui.button("Fermer").clicked() {
            close = true;
        }
    });

    if close {
        panel_state.set_badge_detail(None);
    }
}

/// Affiche la grille ou son overlay interne. Le détail reste dans le même
/// `Frame` et la même viewport native, avec bouton, fond et Échap pour fermer.
pub fn show(
    ui: &mut egui::Ui,
    _view: &mut InventoryView,
    panel_state: &mut PanelState,
    textures: &BadgeTextures,
    entries: &[OwnedBadge],
    side: crate::panel::PanelSide,
) {
    if let Some(selected) = panel_state.badge_detail() {
        if !entries.iter().any(|entry| entry.badge_index == selected) {
            panel_state.set_badge_detail(None);
        }
    }
    let detail_open = panel_state.badge_detail().is_some();
    let panel_height = inventory_panel_height(entries.len(), detail_open);
    panel_frame(detail_open, side).show(ui, |ui| {
        ui.set_width(PANEL_WIDTH - 2.0 * PANEL_MARGIN);
        ui.set_min_height(panel_height - 2.0 * PANEL_MARGIN);
        if detail_open {
            show_detail(ui, panel_state, textures, entries, panel_height);
            return;
        }

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("INVENTAIRE")
                    .strong()
                    .size(14.0)
                    .color(PINK),
            );
        });
        ui.label(
            egui::RichText::new(format!(
                "{} badge{}",
                entries.len(),
                if entries.len() > 1 { "s" } else { "" }
            ))
            .size(11.0)
            .color(HAIR),
        );
        ui.add_space(12.0);

        let scroll_height = (panel_height - PANEL_CHROME_HEIGHT).clamp(64.0, 464.0);
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .id_source(ui.id().with("iwd-v2-inventory-grid-scroll"))
            .max_height(scroll_height)
            // La grille occupe toute la largeur du panneau. Sans cela, egui
            // rétrécit la zone autour du badge et colle l'ascenseur à celui-ci.
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Les espacements de la grille sont déjà explicites (GRID_GAP).
                // L'espacement automatique d'egui ajouterait une ligne fantôme
                // et provoquerait un scroll même avec un seul badge.
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let rows = grid_row_count(entries.len());
                for (row_index, chunk) in entries.chunks(GRID_COLUMNS).enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        let available = ui.available_width();
                        // Dans un layout horizontal, add_space centre bien la
                        // rangée sans ajouter de hauteur parasite à la grille.
                        ui.add_space(grid_row_horizontal_offset(available, chunk.len()));
                        for (column, entry) in chunk.iter().enumerate() {
                            let response = paint_texture(
                                ui,
                                textures.x64(entry.badge_index),
                                BADGE_CELL_SIZE,
                                Sense::click(),
                            );
                            if response.clicked() {
                                clicked = Some(entry.badge_index);
                            }
                            if column + 1 < chunk.len() {
                                ui.add_space(GRID_GAP);
                            }
                        }
                    });
                    if row_index + 1 < rows {
                        ui.add_space(GRID_GAP);
                    }
                }
            });
        if let Some(selected) = clicked {
            panel_state.set_badge_detail(Some(selected));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{ItemDefinition, ItemInstance};

    fn definition(rank: u8) -> ItemDefinition {
        let badge = &BADGES[usize::from(rank - 1)];
        ItemDefinition {
            definition_id: format!("badge.v2.{rank:02}"),
            category: ItemCategory::Badge,
            name: badge.name.to_string(),
            unique: true,
            kind: ItemKind::Badge {
                rank,
                threshold: badge.threshold,
            },
        }
    }

    fn item(rank: u8, sequence: u64) -> ItemInstance {
        ItemInstance {
            instance_id: format!("badge-instance.v2.{rank:02}"),
            definition_id: format!("badge.v2.{rank:02}"),
            category: ItemCategory::Badge,
            quantity: 1,
            acquired_sequence: sequence,
            origin: ItemOrigin::BadgeThreshold,
            state: ItemState::Owned,
            section: InventorySection::Badges,
        }
    }

    #[test]
    fn grid_and_panel_heights_match_the_validated_bounds() {
        assert_eq!(grid_row_count(0), 0);
        assert_eq!(grid_row_count(1), 1);
        assert_eq!(grid_row_count(4), 1);
        assert_eq!(grid_row_count(5), 2);
        assert_eq!(grid_height(0), 0.0);
        assert_eq!(grid_height(4), 64.0);
        assert_eq!(grid_height(5), 140.0);
        assert_eq!(grid_height(19), 368.0);
        assert_eq!(inventory_base_height(0), 220.0);
        assert_eq!(inventory_base_height(1), 220.0);
        assert_eq!(inventory_base_height(5), 290.0);
        assert_eq!(inventory_base_height(19), 518.0);
        assert_eq!(inventory_base_height(100), 614.0);
        assert_eq!(inventory_panel_height(1, true), 430.0);
        assert_eq!(inventory_panel_height(100, true), 614.0);
    }

    #[test]
    fn grid_has_four_columns_and_twelve_pixel_gaps() {
        // Quatre cellules de 64 px et trois intervalles de 12 px.
        assert_eq!(grid_row_width(4), 292.0);
        assert_eq!(grid_cell_offset(0), Vec2::new(0.0, 0.0));
        assert_eq!(grid_cell_offset(1), Vec2::new(76.0, 0.0));
        assert_eq!(grid_cell_offset(2), Vec2::new(152.0, 0.0));
        assert_eq!(grid_cell_offset(3), Vec2::new(228.0, 0.0));
        assert_eq!(grid_cell_offset(4), Vec2::new(0.0, 76.0));
        assert_eq!(DETAIL_BADGE_SIZE, 128.0);
    }

    #[test]
    fn grid_centering_is_horizontal_and_preserves_the_content_height() {
        assert_eq!(grid_row_horizontal_offset(328.0, 1), 132.0);
        assert_eq!(grid_row_horizontal_offset(328.0, 4), 18.0);
        assert_eq!(grid_row_horizontal_offset(40.0, 4), 0.0);
        assert_eq!(grid_height(1), BADGE_CELL_SIZE);
        assert_eq!(grid_height(5), 2.0 * BADGE_CELL_SIZE + GRID_GAP);
    }

    #[test]
    fn all_nineteen_validated_descriptions_are_present() {
        assert_eq!(BADGE_DESCRIPTIONS.len(), BADGES.len());
        assert!(BADGE_DESCRIPTIONS
            .iter()
            .all(|description| !description.is_empty()));
        assert!(BADGE_DESCRIPTIONS[0].contains("Nos innombrables parties de Counter-Strike"));
        assert!(BADGE_DESCRIPTIONS[12].contains("Porc un jour, Porc toujours"));
        assert_eq!(BADGE_DESCRIPTIONS[18], "Vestra ira, nostra voluptas.");
        assert_eq!(BADGES[17].threshold, 1_000_000);
        assert_eq!(BADGES[18].threshold, 2_000_000);
    }

    #[test]
    fn owned_badges_keep_acquisition_order_and_ignore_generic_objects() {
        let generic = ItemDefinition {
            definition_id: "generic.v2.one".to_string(),
            category: ItemCategory::Object,
            name: "Objet V3".to_string(),
            unique: false,
            kind: ItemKind::Generic,
        };
        let generic_item = ItemInstance {
            instance_id: "generic-instance".to_string(),
            definition_id: generic.definition_id.clone(),
            category: ItemCategory::Object,
            quantity: 2,
            acquired_sequence: 2,
            origin: ItemOrigin::Generic,
            state: ItemState::Owned,
            section: InventorySection::Objects,
        };
        let snapshot = InventorySnapshot {
            definitions: vec![definition(2), generic, definition(1)],
            items: vec![item(1, 3), generic_item, item(2, 1)],
        };
        let badges = owned_badges(&snapshot);
        assert_eq!(badges.len(), 2);
        assert_eq!(badges[0].badge_index, 1);
        assert_eq!(badges[1].badge_index, 0);
        assert_eq!(badges[0].acquired_sequence, 1);
        assert_eq!(badges[1].acquired_sequence, 3);
    }

    #[test]
    fn unknown_or_inconsistent_badges_are_not_invented_by_the_ui() {
        let mut wrong = definition(1);
        wrong.kind = ItemKind::Badge {
            rank: 1,
            threshold: 999,
        };
        let snapshot = InventorySnapshot {
            definitions: vec![wrong],
            items: vec![item(1, 1), item(2, 2)],
        };
        assert!(owned_badges(&snapshot).is_empty());

        let mut custom = definition(1);
        custom.definition_id = "badge.custom".to_string();
        let mut custom_item = item(1, 1);
        custom_item.definition_id = custom.definition_id.clone();
        custom_item.instance_id = "custom-instance".to_string();
        let snapshot = InventorySnapshot {
            definitions: vec![custom],
            items: vec![custom_item],
        };
        assert!(owned_badges(&snapshot).is_empty());
    }

    #[test]
    fn duplicate_badge_instances_are_not_drawn_twice() {
        let snapshot = InventorySnapshot {
            definitions: vec![definition(1)],
            items: vec![item(1, 1), item(1, 2)],
        };
        let badges = owned_badges(&snapshot);
        assert_eq!(badges.len(), 1);
        assert_eq!(badges[0].acquired_sequence, 1);
    }
}

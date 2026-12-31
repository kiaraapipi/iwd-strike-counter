//! Éléments partagés par les panneaux V2 natifs.
//!
//! Ce module ne lit ni ne modifie le compteur V1 et ne crée aucune fenêtre de
//! système d'exploitation supplémentaire. `V2UiState` coordonne ses transitions.

use eframe::egui::{self, Color32, Rounding, Stroke, Vec2};
use std::time::Duration;

pub const PANEL_WIDTH: f32 = 360.0;
pub const MAX_PANEL_HEIGHT: f32 = 614.0;
pub const PANEL_RADIUS: f32 = 16.0;
pub const PANEL_MARGIN: f32 = 16.0;
pub const PANEL_ANIMATION: Duration = Duration::from_millis(180);
pub const SHADOW_MARGIN: f32 = 64.0;

pub const PINK: Color32 = Color32::from_rgb(240, 46, 145);
pub const NIGHT: Color32 = Color32::from_rgb(17, 28, 56);
pub const STITCH: Color32 = Color32::from_rgb(8, 15, 34);
pub const WHITE: Color32 = Color32::WHITE;
pub const HAIR: Color32 = Color32::from_rgb(246, 198, 220);
pub const LIPS: Color32 = Color32::from_rgb(200, 141, 159);
pub const EYES: Color32 = Color32::from_rgb(25, 45, 80);
pub const GOLD: Color32 = Color32::from_rgb(245, 197, 66);
pub const SILVER: Color32 = Color32::from_rgb(192, 199, 209);
pub const BRONZE: Color32 = Color32::from_rgb(208, 138, 78);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelKind {
    Settings,
    Ranking,
    Inventory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // Charge détaillée vérifiée par les tests de transition.
pub enum PanelCommand {
    Open(PanelKind),
    Close,
    CloseThenOpen {
        closing: PanelKind,
        opening: PanelKind,
    },
}

/// Machine d'état des panneaux. Pendant `CloseThenOpen`, aucun panneau n'est
/// ouvert : le nouveau ne devient visible qu'après `finish_close`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PanelState {
    open: Option<PanelKind>,
    pending: Option<PanelKind>,
    closing: Option<PanelKind>,
    badge_detail: Option<usize>,
}

impl PanelState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&self) -> Option<PanelKind> {
        self.open
    }

    /// Panneau à dessiner : pendant une transition, l'ancien reste visible
    /// jusqu'à la fin de sa fermeture, sans être considéré comme ouvert.
    pub fn displayed(&self) -> Option<PanelKind> {
        self.open.or(self.closing)
    }

    /// Destination logique, y compris pendant le remplacement d'un panneau.
    /// Contrairement à `open`, elle ne retourne pas brusquement à `None`
    /// pendant un `CloseThenOpen`, ce qui évite de faire clignoter le widget.
    pub fn destination(&self) -> Option<PanelKind> {
        self.open.or(self.pending)
    }

    #[cfg(test)]
    pub fn pending(&self) -> Option<PanelKind> {
        self.pending
    }

    #[cfg(test)]
    pub fn closing(&self) -> Option<PanelKind> {
        self.closing
    }

    pub fn badge_detail(&self) -> Option<usize> {
        self.badge_detail
    }

    pub fn is_transitioning(&self) -> bool {
        self.closing.is_some()
    }

    fn begin_close(&mut self) -> bool {
        self.badge_detail = None;
        self.pending = None;
        if let Some(current) = self.open.take() {
            self.closing = Some(current);
            true
        } else {
            false
        }
    }

    pub fn request(&mut self, requested: PanelKind) -> PanelCommand {
        self.badge_detail = None;
        if self.is_transitioning() {
            // Une nouvelle intention remplace la destination, jamais l'ancien panneau.
            self.pending = Some(requested);
            return PanelCommand::CloseThenOpen {
                closing: self.closing.unwrap_or(requested),
                opening: requested,
            };
        }

        match self.open {
            Some(current) if current == requested => {
                self.begin_close();
                PanelCommand::Close
            }
            Some(current) => {
                self.open = None;
                self.closing = Some(current);
                self.pending = Some(requested);
                PanelCommand::CloseThenOpen {
                    closing: current,
                    opening: requested,
                }
            }
            None => {
                self.open = Some(requested);
                PanelCommand::Open(requested)
            }
        }
    }

    /// À appeler uniquement après l'animation de fermeture de 180 ms.
    pub fn finish_close(&mut self) -> Option<PanelKind> {
        self.closing.take()?;
        let opened = self.pending.take();
        self.open = opened;
        opened
    }

    pub fn close(&mut self) -> bool {
        let had_state = self.open.is_some()
            || self.pending.is_some()
            || self.closing.is_some()
            || self.badge_detail.is_some();
        self.open = None;
        self.pending = None;
        self.closing = None;
        self.badge_detail = None;
        had_state
    }

    pub fn set_badge_detail(&mut self, badge_index: Option<usize>) {
        if self.open == Some(PanelKind::Inventory) {
            self.badge_detail = badge_index;
        }
    }

    /// Échap ferme d'abord le détail, puis le panneau. Renvoie true si l'état change.
    pub fn escape(&mut self) -> bool {
        if self.badge_detail.take().is_some() {
            return true;
        }
        if self.is_transitioning() {
            return self.close();
        }
        self.begin_close()
    }

    /// Le passage en Compact ferme Classement et Inventaire, mais conserve
    /// Paramètres, y compris lorsque celui-ci était la destination d'une transition.
    pub fn enter_compact(&mut self) -> bool {
        let destination = if self.is_transitioning() {
            self.pending
        } else {
            self.open
        };
        if destination == Some(PanelKind::Settings) {
            let changed = self.open != Some(PanelKind::Settings)
                || self.is_transitioning()
                || self.badge_detail.is_some();
            self.open = Some(PanelKind::Settings);
            self.pending = None;
            self.closing = None;
            self.badge_detail = None;
            changed
        } else {
            self.close()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelSide {
    Above,
    Below,
}

impl PanelSide {
    fn corners(self, outer: f32, joint: f32) -> Rounding {
        let (top, bottom) = match self {
            Self::Above => (outer, joint),
            Self::Below => (joint, outer),
        };
        Rounding {
            nw: top,
            ne: top,
            sw: bottom,
            se: bottom,
        }
    }

    pub fn panel(self, radius: f32) -> Rounding {
        self.corners(radius, 0.0)
    }

    pub fn counter(self, radius: f32, opening: f32) -> Rounding {
        self.corners(radius * (1.0 - opening.clamp(0.0, 1.0)), radius)
    }
}

pub fn panel_frame(detail_open: bool, side: PanelSide) -> egui::Frame {
    egui::Frame::none()
        .fill(if detail_open {
            Color32::from_rgb(3, 7, 18)
        } else {
            NIGHT
        })
        .stroke(Stroke::new(1.0_f32, PINK.gamma_multiply(0.55)))
        .rounding(side.panel(PANEL_RADIUS))
        .inner_margin(egui::Margin {
            left: PANEL_MARGIN,
            right: PANEL_MARGIN,
            top: PANEL_MARGIN,
            bottom: PANEL_MARGIN,
        })
}

/// Taille de viewport native de départ, marges transparentes de 64 px incluses.
/// Le panneau est attaché au-dessus du widget sans déplacer sa largeur.
#[allow(dead_code)] // Référence géométrique conservée pour les recettes natives.
pub fn native_viewport_size(widget_size: Vec2, panel_height: Option<f32>) -> Vec2 {
    let panel_height = panel_height.unwrap_or(0.0).clamp(0.0, MAX_PANEL_HEIGHT);
    let content_width = if panel_height > 0.0 {
        widget_size.x.max(PANEL_WIDTH)
    } else {
        widget_size.x
    };
    let content = Vec2::new(content_width, widget_size.y + panel_height);
    content + Vec2::splat(SHADOW_MARGIN * 2.0)
}

/// Format français déterministe, sans dépendre de la locale du système.
pub fn format_integer(value: u64) -> String {
    let digits = value.to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            formatted.push('\u{202f}');
        }
        formatted.push(character);
    }
    formatted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_are_exclusive_and_the_new_one_waits_for_the_close() {
        let mut state = PanelState::new();
        assert_eq!(
            state.request(PanelKind::Settings),
            PanelCommand::Open(PanelKind::Settings)
        );
        assert_eq!(
            state.request(PanelKind::Ranking),
            PanelCommand::CloseThenOpen {
                closing: PanelKind::Settings,
                opening: PanelKind::Ranking
            }
        );
        assert_eq!(state.open(), None);
        assert_eq!(state.displayed(), Some(PanelKind::Settings));
        assert_eq!(state.closing(), Some(PanelKind::Settings));
        assert_eq!(state.pending(), Some(PanelKind::Ranking));
        assert_eq!(state.destination(), Some(PanelKind::Ranking));
        assert_eq!(state.finish_close(), Some(PanelKind::Ranking));
        assert_eq!(state.open(), Some(PanelKind::Ranking));
        assert_eq!(state.destination(), Some(PanelKind::Ranking));
        assert_eq!(state.displayed(), Some(PanelKind::Ranking));
        assert!(!state.is_transitioning());
    }

    #[test]
    fn clicking_the_open_panel_closes_it_without_opening_another() {
        let mut state = PanelState::new();
        state.request(PanelKind::Inventory);
        assert_eq!(state.request(PanelKind::Inventory), PanelCommand::Close);
        assert_eq!(state.open(), None);
        assert_eq!(state.pending(), None);
        assert_eq!(state.destination(), None);
        assert_eq!(state.displayed(), Some(PanelKind::Inventory));
        assert!(state.is_transitioning());
        assert_eq!(state.finish_close(), None);
        assert_eq!(state.displayed(), None);
        assert!(!state.is_transitioning());
    }

    #[test]
    fn escape_closes_detail_before_the_panel() {
        let mut state = PanelState::new();
        state.request(PanelKind::Inventory);
        state.set_badge_detail(Some(3));
        assert!(state.escape());
        assert_eq!(state.open(), Some(PanelKind::Inventory));
        assert_eq!(state.badge_detail(), None);
        assert!(state.escape());
        assert_eq!(state.open(), None);
        assert_eq!(state.displayed(), Some(PanelKind::Inventory));
        assert_eq!(state.finish_close(), None);
        assert_eq!(state.displayed(), None);
    }

    #[test]
    fn compact_closes_ranking_and_inventory_but_preserves_settings() {
        let mut state = PanelState::new();
        state.request(PanelKind::Ranking);
        assert!(state.enter_compact());
        assert_eq!(state.open(), None);
        state.request(PanelKind::Settings);
        assert!(!state.enter_compact());
        assert_eq!(state.open(), Some(PanelKind::Settings));

        state.request(PanelKind::Ranking);
        state.request(PanelKind::Settings);
        assert!(state.is_transitioning());
        assert!(state.enter_compact());
        assert_eq!(state.open(), Some(PanelKind::Settings));
        assert!(!state.is_transitioning());
    }

    #[test]
    fn only_the_shared_edge_is_square_in_both_directions() {
        for side in [PanelSide::Above, PanelSide::Below] {
            assert_eq!(side.counter(20.0, 0.0), Rounding::same(20.0));
            let main = side.counter(20.0, 1.0);
            let half = side.counter(20.0, 0.5);
            for panel in [
                side.panel(20.0),
                panel_frame(false, side).rounding,
                panel_frame(true, side).rounding,
            ] {
                assert_eq!(panel.nw, panel.ne);
                assert_eq!(panel.sw, panel.se);
                assert_eq!(main.nw, main.ne);
                assert_eq!(main.sw, main.se);
                match side {
                    PanelSide::Above => {
                        assert_eq!((main.nw, panel.sw), (0.0, 0.0));
                        assert_eq!((half.nw, half.sw), (10.0, 20.0));
                        assert!(panel.nw > 0.0 && main.sw == 20.0);
                    }
                    PanelSide::Below => {
                        assert_eq!((main.sw, panel.nw), (0.0, 0.0));
                        assert_eq!((half.nw, half.sw), (20.0, 10.0));
                        assert!(panel.sw > 0.0 && main.nw == 20.0);
                    }
                }
            }
        }
    }

    #[test]
    fn native_viewport_contains_widget_panel_and_shadow_margins() {
        assert_eq!(
            native_viewport_size(Vec2::new(360.0, 202.0), Some(614.0)),
            Vec2::new(488.0, 944.0)
        );
        assert_eq!(
            native_viewport_size(Vec2::new(250.0, 80.0), None),
            Vec2::new(378.0, 208.0)
        );
    }

    #[test]
    fn integer_formatting_is_stable_and_french() {
        assert_eq!(format_integer(0), "0");
        assert_eq!(format_integer(999), "999");
        assert_eq!(format_integer(1_000), "1\u{202f}000");
        assert_eq!(format_integer(2_000_000), "2\u{202f}000\u{202f}000");
        assert_eq!(
            format_integer(u64::MAX),
            "18\u{202f}446\u{202f}744\u{202f}073\u{202f}709\u{202f}551\u{202f}615"
        );
    }
}

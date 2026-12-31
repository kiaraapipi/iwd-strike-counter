//! Coordination des composants V2 natifs dans la viewport unique.
//!
//! `ClickerApp` fournit les instantanés du domaine et du registre. Ici, aucune
//! donnée V1 n'est convertie en état V2 et aucune horloge n'est avancée dans `show`.

use crate::{
    badges::BadgeTextures,
    inventory_view::{self, InventoryView, OwnedBadge},
    net::{poll_interval, RegistrySnapshot},
    panel::{PanelCommand, PanelKind, PanelState, PANEL_ANIMATION},
    ranking_view::{self, RankingPanel, RankingView},
    widget_view::WidgetMode,
};
use eframe::egui;
use std::time::Duration;

#[derive(Debug)]
pub struct V2UiState {
    panels: PanelState,
    ranking: RankingView,
    inventory: InventoryView,
    mode: WidgetMode,
    close_elapsed: Duration,
}

impl Default for V2UiState {
    fn default() -> Self {
        Self {
            panels: PanelState::new(),
            ranking: RankingView::new(),
            inventory: InventoryView::new(),
            mode: WidgetMode::Normal,
            close_elapsed: Duration::ZERO,
        }
    }
}

impl V2UiState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mode(&self) -> WidgetMode {
        self.mode
    }

    pub fn panel_state(&self) -> &PanelState {
        &self.panels
    }

    pub fn set_mode(&mut self, mode: WidgetMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.close_elapsed = Duration::ZERO;
        if mode == WidgetMode::Compact {
            self.panels.enter_compact();
        }
    }

    /// Retourne None si Classement/Inventaire est demandé en Compact.
    pub fn request_panel(&mut self, requested: PanelKind) -> Option<PanelCommand> {
        if self.mode == WidgetMode::Compact
            && matches!(requested, PanelKind::Ranking | PanelKind::Inventory)
        {
            self.panels.enter_compact();
            return None;
        }
        if !self.panels.is_transitioning() {
            self.close_elapsed = Duration::ZERO;
        }
        Some(self.panels.request(requested))
    }

    /// Fait avancer la fermeture avant toute ouverture différée.
    pub fn advance(&mut self, elapsed: Duration) {
        if !self.panels.is_transitioning() {
            return;
        }
        self.close_elapsed = self.close_elapsed.saturating_add(elapsed);
        if self.close_elapsed >= PANEL_ANIMATION {
            let _ = self.panels.finish_close();
            self.close_elapsed = Duration::ZERO;
        }
    }

    pub fn escape(&mut self) -> bool {
        self.close_elapsed = Duration::ZERO;
        self.panels.escape()
    }

    #[allow(dead_code)] // Commande globale conservée pour les recettes de transition.
    pub fn close_all(&mut self) -> bool {
        self.close_elapsed = Duration::ZERO;
        self.panels.close()
    }

    /// Seul le Classement ouvert accélère le polling, conformément au CDC.
    pub fn ranking_polling_open(&self) -> bool {
        self.mode == WidgetMode::Normal
            && !self.panels.is_transitioning()
            && self.panels.open() == Some(PanelKind::Ranking)
    }

    #[allow(dead_code)] // Référence de rythme conservée pour les recettes réseau.
    pub fn polling_interval(&self) -> Duration {
        poll_interval(self.ranking_polling_open())
    }

    /// Dessine le panneau affiché. Paramètres reste dessiné par `ClickerApp`.
    /// L'avancement des transitions est effectué une fois par frame dans `update`.
    pub fn show(&mut self, ui: &mut egui::Ui, frame: &V2Frame<'_>) {
        match self.panels.displayed() {
            Some(PanelKind::Ranking) if self.mode == WidgetMode::Normal => {
                ranking_view::show(
                    ui,
                    &mut self.ranking,
                    &RankingPanel {
                        snapshot: frame.snapshot,
                        network_available: frame.network_available,
                    },
                    frame.elapsed,
                    frame.side,
                );
            }
            Some(PanelKind::Inventory)
                if self.mode == WidgetMode::Normal && !frame.owned_badges.is_empty() =>
            {
                inventory_view::show(
                    ui,
                    &mut self.inventory,
                    &mut self.panels,
                    frame.textures,
                    frame.owned_badges,
                    frame.side,
                );
            }
            Some(PanelKind::Inventory) => {
                let _ = self.panels.close();
            }
            _ => {}
        }
    }
}

pub struct V2Frame<'a> {
    pub side: crate::panel::PanelSide,
    pub snapshot: &'a RegistrySnapshot,
    pub owned_badges: &'a [OwnedBadge],
    pub textures: &'a BadgeTextures,
    pub network_available: bool,
    pub elapsed: Duration,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_waits_for_the_full_close_animation() {
        let mut state = V2UiState::new();
        let _ = state.request_panel(PanelKind::Settings);
        let _ = state.request_panel(PanelKind::Ranking);
        assert_eq!(state.panel_state().open(), None);
        assert_eq!(state.panel_state().displayed(), Some(PanelKind::Settings));
        assert!(!state.ranking_polling_open());
        state.advance(Duration::from_millis(179));
        assert_eq!(state.panel_state().open(), None);
        state.advance(Duration::from_millis(1));
        assert_eq!(state.panel_state().open(), Some(PanelKind::Ranking));
        assert!(state.ranking_polling_open());
    }

    #[test]
    fn closing_keeps_the_old_panel_until_the_animation_finishes() {
        let mut state = V2UiState::new();
        let _ = state.request_panel(PanelKind::Settings);
        let _ = state.request_panel(PanelKind::Settings);
        assert_eq!(state.panel_state().open(), None);
        assert_eq!(state.panel_state().displayed(), Some(PanelKind::Settings));
        state.advance(Duration::from_millis(179));
        assert_eq!(state.panel_state().displayed(), Some(PanelKind::Settings));
        state.advance(Duration::from_millis(1));
        assert_eq!(state.panel_state().displayed(), None);
    }

    #[test]
    fn polling_uses_five_seconds_closed_and_one_second_for_ranking() {
        let mut state = V2UiState::new();
        assert_eq!(state.polling_interval(), Duration::from_secs(5));
        let _ = state.request_panel(PanelKind::Settings);
        assert_eq!(state.polling_interval(), Duration::from_secs(5));
        let _ = state.request_panel(PanelKind::Ranking);
        assert_eq!(state.polling_interval(), Duration::from_secs(5));
        state.advance(PANEL_ANIMATION);
        assert_eq!(state.polling_interval(), Duration::from_secs(1));
        let _ = state.request_panel(PanelKind::Ranking);
        assert_eq!(state.polling_interval(), Duration::from_secs(5));
    }

    #[test]
    fn compact_rejects_ranking_and_inventory_and_closes_them() {
        let mut state = V2UiState::new();
        let _ = state.request_panel(PanelKind::Ranking);
        state.set_mode(WidgetMode::Compact);
        assert_eq!(state.panel_state().open(), None);
        assert_eq!(state.request_panel(PanelKind::Ranking), None);
        assert_eq!(state.request_panel(PanelKind::Inventory), None);
        assert!(!state.ranking_polling_open());
        let _ = state.request_panel(PanelKind::Settings);
        assert_eq!(state.panel_state().open(), Some(PanelKind::Settings));
    }

    #[test]
    fn escape_and_close_all_clear_detail_and_transitions() {
        let mut state = V2UiState::new();
        let _ = state.request_panel(PanelKind::Inventory);
        state.panels.set_badge_detail(Some(2));
        assert!(state.escape());
        assert_eq!(state.panel_state().badge_detail(), None);
        assert_eq!(state.panel_state().open(), Some(PanelKind::Inventory));
        let _ = state.request_panel(PanelKind::Settings);
        assert!(state.panel_state().is_transitioning());
        assert!(state.close_all());
        assert_eq!(state.panel_state().open(), None);
        assert!(!state.panel_state().is_transitioning());
    }
}

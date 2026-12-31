mod badge_view;
mod diagnostic;
#[cfg(target_os = "linux")]
mod input_access;
mod pointer_frame;
mod repaint;
mod reset_tray;
mod surface;

use self::badge_view::*;
use self::reset_tray::*;

use crate::{
    audio::SoundBoard,
    badges::BadgeTextures,
    capture::{CaptureHandle, CaptureStatus},
    core::v2::DomainEvent,
    core::{Badge, BadgeRarity, BADGES},
    fonts::font,
    inventory_view::{self, OwnedBadge},
    message::{AppEvent, SaveCommand},
    net::{
        LocalIdentity, NetError, NetworkDiagnostic, NetworkHandle, PseudoPersistence,
        PseudoUpdateError, RegistrySnapshot,
    },
    panel::{PanelKind, PanelSide},
    ranking_view,
    rendering::{self, GlassRenderer},
    runtime::SharedV2,
    saver::SaverHandle,
    v2_ui::{V2Frame, V2UiState},
    widget_view::{self, WidgetMode},
};
use eframe::egui::viewport::WindowLevel;
use eframe::egui::{
    self, Color32, CursorIcon, Id, Pos2, Rect, Rounding, Sense, Stroke, Vec2, ViewportCommand,
};
use eframe::egui_glow::{self, glow};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{
    mpsc::{Receiver, Sender, TryRecvError},
    Arc, Mutex,
};
use std::time::Duration;

pub const NORMAL_SIZE: Vec2 = Vec2::new(360.0, 202.0);
pub const COMPACT_SIZE: Vec2 = Vec2::new(250.0, 80.0);
pub const SETTINGS_SIZE: Vec2 = Vec2::new(360.0, 614.0);
pub const SETTINGS_CONFIRM_SIZE: Vec2 = Vec2::new(360.0, 752.0);
// La maquette déborde au maximum de 42 px latéralement, 56 px vers le haut
// et 60 px vers le bas. Une marge uniforme de 64 px couvre ces trois cas.
pub const SHADOW_MARGIN: f32 = 64.0;
pub const SCREEN_MARGIN: f32 = 16.0;
pub const DEFAULT_ALWAYS_ON_TOP: bool = false;

pub fn with_shadow_margins(size: Vec2) -> Vec2 {
    size + Vec2::splat(SHADOW_MARGIN * 2.0)
}

pub fn default_window_level() -> WindowLevel {
    window_level(DEFAULT_ALWAYS_ON_TOP)
}

pub const GEAR_SIZE: f32 = 38.0;
const COMPACT_BADGE_SIZE: f32 = 64.0;
const NORMAL_BADGE_SIZE: f32 = 128.0;
const NORMAL_BADGE_MARGIN_X: f32 = 12.0;
const NORMAL_BADGE_MARGIN_BOTTOM: f32 = 6.0;
const NORMAL_BADGE_HEADER_HEIGHT: f32 = 38.0;
const NORMAL_HEADER_HEIGHT: f32 = 44.0;
// 38 px d’en-tête + 30 px de réserve historique : le badge garde exactement
// sa position validée pendant les transitions, mais le compteur passe à droite.
const NORMAL_BADGE_TOP_OFFSET: f32 = 68.0;
const NORMAL_BADGE_COUNTER_TOP_GAP: f32 = 8.0;
const NORMAL_BADGE_COUNTER_NAME_GAP: f32 = 6.0;
const NORMAL_BADGE_COUNTER_MIN_HEIGHT: f32 = 54.0;
const NORMAL_BADGE_TOTAL_MAX_FONT_SIZE: f32 = 80.0;
const NORMAL_BADGE_TOTAL_MIN_FONT_SIZE: f32 = 6.0;
const NORMAL_BADGE_CLICS_FONT_SIZE: f32 = 11.0;
const NORMAL_BADGE_COUNTER_SECTION_GAP: f32 = 4.0;
const NORMAL_BADGE_NAME_HEIGHT: f32 = 18.0;
const NORMAL_BADGE_NAME_FONT_SIZE: f32 = 14.0;
const NORMAL_BADGE_NAME_MIN_FONT_SIZE: f32 = 9.0;
const NORMAL_BADGE_NAME_GAP: f32 = 12.0;
const GEAR_TEETH: usize = 8;
const GEAR_TOOTH_HALF_ANGLE: f32 = 0.20;
const OPEN_HERE_SIZE: Vec2 = Vec2::new(104.0, 32.0);
const HINGE_SCREW_OFFSETS: [f32; 2] = [9.5, 32.5];
const HINGE_SCREW_CENTER_Y: f32 = 8.5;

const PANEL_ANIMATION_SECONDS: f32 = 0.18;
const VIEWPORT_COMMAND_TIMEOUT_SECONDS: f64 = 0.5;
const DOMAIN_SYNC_INTERVAL: Duration = Duration::from_millis(250);
const REGISTRY_SYNC_OPEN: Duration = Duration::from_millis(250);
const REGISTRY_SYNC_CLOSED: Duration = Duration::from_secs(1);
const RESET_TRAY_ANIMATION_SECONDS: f32 = 0.44;
const RESET_TRAY_HEIGHT: f32 = 240.0;
const RESET_MAX_DIGITS: usize = 20;
const MODE_ANIMATION_SECONDS: f32 = 0.18;
const TOGGLE_ANIMATION_SECONDS: f32 = 0.16;
const BADGE_ANIMATION_SECONDS: f64 = 0.36;
const GEAR_OPEN_ANGLE_DEGREES: f32 = 35.0;
const COMPACT_PADDING_LEFT: f32 = 16.0;
const COMPACT_PADDING_RIGHT: f32 = 12.0;
const COMPACT_CONTENT_GAP: f32 = 10.0;
const COMPACT_BADGE_PADDING: f32 = 8.0;
const COMPACT_BADGE_GAP: f32 = 6.0;
const COMPACT_RANK_WIDTH: f32 = 38.0;
const COMPACT_RANK_HEIGHT: f32 = 22.0;
const COMPACT_RANK_GEAR_GAP: f32 = 4.0;
const COMPACT_RANK_TEXT_GAP: f32 = 4.0;

const INK: Color32 = Color32::from_rgb(8, 15, 34);
const NAVY: Color32 = Color32::from_rgb(17, 28, 56);
const PANEL_LIGHT: Color32 = Color32::from_rgb(29, 45, 79);
const WHITE: Color32 = Color32::WHITE;
const TEXT: Color32 = Color32::from_rgb(244, 247, 255);
const MUTED: Color32 = Color32::from_rgb(169, 182, 211);
const HAIR: Color32 = Color32::from_rgb(246, 198, 220);
const PINK: Color32 = Color32::from_rgb(240, 46, 145);
const PINK_LIGHT: Color32 = Color32::from_rgb(255, 126, 146);
const BLUE: Color32 = Color32::from_rgb(85, 184, 255);
const RED: Color32 = Color32::from_rgb(200, 40, 60);
const RED_BRIGHT: Color32 = Color32::from_rgb(244, 63, 87);
const METAL: Color32 = Color32::from_rgb(148, 163, 184);
const BORDER: Color32 = Color32::from_rgb(83, 97, 126);
const TOGGLE_OFF: Color32 = Color32::from_rgb(38, 51, 78);
const ERROR: Color32 = Color32::from_rgb(255, 110, 130);
const BRASS: Color32 = Color32::from_rgb(143, 106, 55);
const BRASS_LIGHT: Color32 = Color32::from_rgb(215, 183, 122);
const GUNMETAL: Color32 = Color32::from_rgb(25, 29, 34);
const KEY_FACE: Color32 = Color32::from_rgb(74, 75, 71);
const AMBER: Color32 = Color32::from_rgb(255, 179, 92);
const WARNING_YELLOW: Color32 = Color32::from_rgb(247, 198, 0);
const TYPEWRITER_INK: Color32 = Color32::from_rgb(244, 232, 193);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum DisplayMode {
    Compact,
    #[default]
    Normal,
}

#[derive(Clone, Copy, Debug)]
struct MainAnchor {
    center_x: f32,
    bottom_y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    viewport_size: Vec2,
    main_size: Vec2,
    main_offset: Vec2,
    panel_offset: Vec2,
    panel_size: Vec2,
    panel_present: bool,
}

impl Layout {
    fn compute(mode_animation: f32, panel_present: bool) -> Self {
        Self::compute_with_reset(mode_animation, panel_present, 0.0)
    }

    fn compute_with_reset(mode_animation: f32, panel_present: bool, reset_animation: f32) -> Self {
        let panel_height = lerp(
            SETTINGS_SIZE.y,
            SETTINGS_CONFIRM_SIZE.y,
            reset_animation.clamp(0.0, 1.0),
        );
        Self::compute_with_panel_height(mode_animation, panel_present, panel_height)
    }

    fn compute_with_panel_height(
        mode_animation: f32,
        panel_present: bool,
        requested_panel_height: f32,
    ) -> Self {
        let mode_animation = mode_animation.clamp(0.0, 1.0);
        let main_size = Vec2::new(
            lerp(COMPACT_SIZE.x, NORMAL_SIZE.x, mode_animation),
            lerp(COMPACT_SIZE.y, NORMAL_SIZE.y, mode_animation),
        );
        let panel_height = if panel_present {
            requested_panel_height.clamp(0.0, SETTINGS_CONFIRM_SIZE.y)
        } else {
            0.0
        };
        let content_size = Vec2::new(
            if panel_present {
                SETTINGS_SIZE.x.max(main_size.x)
            } else {
                main_size.x
            },
            main_size.y + panel_height,
        );
        let viewport_size = with_shadow_margins(content_size);
        let main_offset = Vec2::new(
            SHADOW_MARGIN + (content_size.x - main_size.x) * 0.5,
            SHADOW_MARGIN + panel_height,
        );
        let panel_offset = Vec2::new(
            SHADOW_MARGIN + (content_size.x - SETTINGS_SIZE.x) * 0.5,
            SHADOW_MARGIN,
        );
        Self {
            viewport_size,
            main_size,
            main_offset,
            panel_offset,
            panel_size: Vec2::new(SETTINGS_SIZE.x, panel_height),
            panel_present,
        }
    }
}

#[derive(Default)]
struct InterfaceActions {
    toggle_options: bool,
    close_options: bool,
    start_drag: bool,
    mode: Option<DisplayMode>,
    always_on_top: Option<bool>,
    tier_sounds: Option<bool>,
    toggle_cover: bool,
    request_reset: bool,
    cancel_reset: bool,
    reset_digit: Option<u8>,
    reset_backspace: bool,
    confirm_reset: bool,
    apply_total: bool,
    toggle_ranking: bool,
    toggle_inventory: bool,
    apply_pseudo: bool,
    open_diagnostic: bool,
    close_diagnostic: bool,
    retry_capture: bool,
    add_manual_peer: bool,
    interface: Option<Option<std::net::Ipv4Addr>>,
}

impl InterfaceActions {
    fn merge(&mut self, other: Self) {
        self.toggle_options |= other.toggle_options;
        self.close_options |= other.close_options;
        self.start_drag |= other.start_drag;
        if other.mode.is_some() {
            self.mode = other.mode;
        }
        if other.always_on_top.is_some() {
            self.always_on_top = other.always_on_top;
        }
        if other.tier_sounds.is_some() {
            self.tier_sounds = other.tier_sounds;
        }
        self.toggle_cover |= other.toggle_cover;
        self.request_reset |= other.request_reset;
        self.cancel_reset |= other.cancel_reset;
        if other.reset_digit.is_some() {
            self.reset_digit = other.reset_digit;
        }
        self.reset_backspace |= other.reset_backspace;
        self.confirm_reset |= other.confirm_reset;
        self.apply_total |= other.apply_total;
        self.toggle_ranking |= other.toggle_ranking;
        self.toggle_inventory |= other.toggle_inventory;
        self.apply_pseudo |= other.apply_pseudo;
        self.open_diagnostic |= other.open_diagnostic;
        self.close_diagnostic |= other.close_diagnostic;
        self.retry_capture |= other.retry_capture;
        self.add_manual_peer |= other.add_manual_peer;
        self.interface = other.interface.or(self.interface);
    }
}

fn badge_animation_key_for_index(index: Option<usize>) -> usize {
    index.map_or(0, |index| index + 1)
}

#[derive(Clone, Copy)]
struct MainView<'a> {
    side: PanelSide,
    total: u64,
    current_badge: Option<usize>,
    status: Option<&'a str>,
    badge_textures: &'a BadgeTextures,
    compact: bool,
    options_animation: f32,
    settings_animation: f32,
    settings_open: bool,
    options_locked: bool,
    badge_animation: f32,
    now: f64,
    native_wayland: bool,
    inventory_non_empty: bool,
    rank: Option<(usize, usize)>,
    ranking_open: bool,
    inventory_open: bool,
}

#[derive(Clone, Copy)]
struct SettingsView {
    mode: DisplayMode,
    always_on_top: bool,
    toggle_animation: f32,
    tier_sounds: bool,
    tier_sounds_animation: f32,
    cover_open: bool,
    cover_angle: f32,
    confirming: bool,
    reset_in_flight: bool,
    pulse: f32,
    native_wayland: bool,
    allow_total_edit: bool,
    total_edit_in_flight: bool,
}

struct DiagnosticView<'a> {
    capture: Option<CaptureStatus>,
    network: Option<NetworkDiagnostic>,
    manual_peer_value: &'a mut String,
    diagnostic_error: Option<&'a str>,
    diagnostic_notice: Option<&'a str>,
    native_wayland: bool,
}

impl SettingsView {
    /// La saisie de confirmation ne verrouille plus les autres commandes.
    /// Seule une écriture réellement en cours conserve ce verrouillage.
    fn interaction_locked(&self) -> bool {
        self.reset_in_flight || self.total_edit_in_flight
    }

    fn close_locked(&self) -> bool {
        self.reset_in_flight || self.total_edit_in_flight
    }

    fn cover_locked(&self) -> bool {
        self.reset_in_flight || self.total_edit_in_flight
    }
}

fn options_are_locked(reset_in_flight: bool, total_edit_in_flight: bool) -> bool {
    reset_in_flight || total_edit_in_flight
}

/// Une action extérieure annule la saisie, mais jamais une écriture Reset déjà
/// engagée. Le domaine reste le seul arbitre de la confirmation exacte.
fn outside_action_cancels_confirmation(
    confirming: bool,
    reset_in_flight: bool,
    total_edit_in_flight: bool,
) -> bool {
    confirming && !reset_in_flight && !total_edit_in_flight
}

fn interval_elapsed(last: Option<f64>, now: f64, interval: Duration) -> bool {
    match last {
        Some(previous) => now - previous >= interval.as_secs_f64(),
        None => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoverAlarmTransition {
    Play,
    Stop,
}

fn cover_alarm_transition(was_open: bool, is_open: bool) -> Option<CoverAlarmTransition> {
    match (was_open, is_open) {
        (false, true) => Some(CoverAlarmTransition::Play),
        (_, false) => Some(CoverAlarmTransition::Stop),
        (true, true) => None,
    }
}

struct TotalEditView<'a> {
    value: &'a mut String,
    error: Option<&'a str>,
    notice: Option<&'a str>,
    in_flight: bool,
}

pub struct NetworkSession {
    pub data_dir: PathBuf,
    pub handle: Option<NetworkHandle>,
    pub identity: LocalIdentity,
    pub persistent: bool,
}

impl NetworkSession {
    fn network_available(&self) -> bool {
        self.handle
            .as_ref()
            .is_some_and(|handle| handle.is_available() || handle.has_manual_peers())
    }

    fn diagnostic(&self) -> Option<NetworkDiagnostic> {
        self.handle.as_ref().map(NetworkHandle::diagnostic)
    }
}

fn registry_with_local_fallback(
    shared: &SharedV2,
    network: &NetworkSession,
) -> Result<(RegistrySnapshot, Option<String>), String> {
    let network_error = match network.handle.as_ref() {
        Some(handle) => match handle.registry_snapshot() {
            Ok(registry) => {
                let warning = if handle.is_available() {
                    None
                } else {
                    Some(
                        "Classement réseau dégradé. Les pairs manuels validés et le joueur local restent visibles ; le comptage local continue.".to_string(),
                    )
                };
                return Ok((registry, warning));
            }
            Err(error) => error,
        },
        None => {
            return shared
                .local_registry(&network.identity)
                .map(|registry| (registry, None))
                .map_err(|error| error.to_string());
        }
    };
    match shared.local_registry(&network.identity) {
        Ok(local) => Ok((
            local,
            Some(format!(
                "Classement réseau indisponible : {network_error}. Mode local actif."
            )),
        )),
        Err(local_error) => Err(format!(
            "Classement indisponible : {network_error} ; repli local impossible : {local_error}"
        )),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct SoundKey {
    epoch: u128,
    generation: u64,
    revision: u64,
    badge_index: usize,
}

pub struct ClickerApp {
    shared: SharedV2,
    events: Receiver<AppEvent>,
    command_tx: Sender<SaveCommand>,
    saver: SaverHandle,
    capture: Option<CaptureHandle>,
    network: NetworkSession,
    registry: RegistrySnapshot,
    v2_ui: V2UiState,
    owned_badges: Vec<OwnedBadge>,
    total: u64,
    current_badge: Option<usize>,
    badge_key: usize,
    rendered_badge_key: usize,
    badge_started_at: Option<f64>,
    badge_textures: BadgeTextures,
    audio: SoundBoard,
    played_sounds: HashSet<SoundKey>,
    confirming: bool,
    reset_in_flight: bool,
    confirmation_value: String,
    confirmation_error: Option<String>,
    cover_open: bool,
    positioned: bool,
    pointer_frame: pointer_frame::PointerFrame,
    surface: surface::Surface,
    viewport_configured: bool,
    native_wayland: bool,
    mode: DisplayMode,
    always_on_top: bool,
    applied_layout: Option<Layout>,
    main_anchor: Option<MainAnchor>,
    pending_viewport_origin: Option<Pos2>,
    pending_viewport_started_at: Option<f64>,
    last_options_target: bool,
    last_reset_target: bool,
    last_mode: DisplayMode,
    status: Option<String>,
    warning: Option<String>,
    renderer: Arc<Mutex<GlassRenderer>>,
    allow_total_edit: bool,
    total_edit_value: String,
    total_edit_error: Option<String>,
    total_edit_notice: Option<String>,
    total_edit_in_flight: bool,
    pseudo_edit_value: String,
    pseudo_edit_error: Option<String>,
    pseudo_edit_notice: Option<String>,
    diagnostic_open: bool,
    startup_capture_checked: bool,
    manual_peer_value: String,
    diagnostic_error: Option<String>,
    diagnostic_notice: Option<String>,
    last_update_time: Option<f64>,
    last_domain_sync: Option<f64>,
    last_registry_sync: Option<f64>,
}

impl ClickerApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        shared: SharedV2,
        events: Receiver<AppEvent>,
        saver: SaverHandle,
        capture: Option<CaptureHandle>,
        mut startup_warning: Option<String>,
        native_wayland: bool,
        renderer: Arc<Mutex<GlassRenderer>>,
        badge_textures: BadgeTextures,
        allow_total_edit: bool,
        network: NetworkSession,
    ) -> Self {
        let command_tx = saver.sender();
        let view = shared.view();
        let total = view.virtual_clicks;
        let current_badge = view.current_badge;
        let active_badge = badge_animation_key_for_index(current_badge);
        let owned_badges = inventory_view::owned_badges(&view.inventory);
        let (registry, registry_warning) = match registry_with_local_fallback(&shared, &network) {
            Ok((registry, warning)) => (registry, warning),
            Err(error) => (
                RegistrySnapshot {
                    rows: Vec::new(),
                    pending: 0,
                    incompatible: Vec::new(),
                },
                Some(error),
            ),
        };
        if let Some(error) = registry_warning {
            let previous = startup_warning.take();
            startup_warning = Some(match previous {
                Some(previous) if !previous.is_empty() => format!("{error} {previous}"),
                _ => error,
            });
        }
        let pseudo_edit_value = network.identity.pseudo.clone();
        Self {
            shared,
            events,
            command_tx,
            saver,
            capture,
            network,
            registry,
            v2_ui: V2UiState::new(),
            owned_badges,
            total,
            current_badge,
            badge_key: active_badge,
            rendered_badge_key: usize::MAX,
            badge_started_at: None,
            badge_textures,
            audio: SoundBoard::new(),
            played_sounds: HashSet::new(),
            confirming: false,
            reset_in_flight: false,
            confirmation_value: String::new(),
            confirmation_error: None,
            cover_open: false,
            positioned: false,
            pointer_frame: pointer_frame::PointerFrame::default(),
            surface: surface::Surface::default(),
            viewport_configured: false,
            native_wayland,
            mode: DisplayMode::Normal,
            always_on_top: DEFAULT_ALWAYS_ON_TOP,
            applied_layout: None,
            main_anchor: None,
            pending_viewport_origin: None,
            pending_viewport_started_at: None,
            last_options_target: false,
            last_reset_target: false,
            last_mode: DisplayMode::Normal,
            status: None,
            warning: startup_warning,
            renderer,
            allow_total_edit,
            total_edit_value: total.to_string(),
            total_edit_error: None,
            total_edit_notice: None,
            total_edit_in_flight: false,
            pseudo_edit_value,
            pseudo_edit_error: None,
            pseudo_edit_notice: None,
            diagnostic_open: false,
            startup_capture_checked: false,
            manual_peer_value: String::new(),
            diagnostic_error: None,
            diagnostic_notice: None,
            last_update_time: None,
            last_domain_sync: None,
            last_registry_sync: None,
        }
    }

    fn show_options(&self) -> bool {
        self.v2_ui.panel_state().open() == Some(PanelKind::Settings)
    }

    fn settings_displayed(&self) -> bool {
        self.v2_ui.panel_state().displayed() == Some(PanelKind::Settings)
    }

    fn set_cover_open(&mut self, open: bool) {
        let transition = cover_alarm_transition(self.cover_open, open);
        self.cover_open = open;
        if let Some(CoverAlarmTransition::Play) = transition {
            self.audio.play_cover_alarm();
        } else if let Some(CoverAlarmTransition::Stop) = transition {
            self.audio.stop_cover_alarm();
        }
    }

    fn clear_reset_flow(&mut self) {
        // Une écriture effective verrouille aussi les fermetures indirectes
        // (Échap, changement de panneau ou de mode), pas seulement les boutons.
        if self.reset_in_flight || self.total_edit_in_flight {
            return;
        }
        // Toute fermeture du flux coupe l'alarme, même si le couvercle était déjà fermé.
        self.set_cover_open(false);
        self.confirming = false;
        // Conserver la saisie pendant la rentrée du tiroir évite un clignotement.
        // enter_confirmation la réinitialise avant chaque nouvelle tentative.
    }

    fn cancel_confirmation_for_outside_action(&mut self) {
        if outside_action_cancels_confirmation(
            self.confirming,
            self.reset_in_flight,
            self.total_edit_in_flight,
        ) {
            self.clear_reset_flow();
        }
    }

    fn close_options(&mut self) {
        if self.reset_in_flight || self.total_edit_in_flight {
            return;
        }
        // Fermer Options referme tout le Reset et arrête donc aussi l'alarme.
        // PanelState conserve l'ancien panneau pendant les 180 ms de fermeture.
        if self.show_options() {
            let _ = self.v2_ui.request_panel(PanelKind::Settings);
        }
        self.clear_reset_flow();
        self.pseudo_edit_value = self.network.identity.pseudo.clone();
        self.pseudo_edit_error = None;
        self.pseudo_edit_notice = None;
        self.diagnostic_open = false;
        self.diagnostic_error = None;
        self.diagnostic_notice = None;
        if self.allow_total_edit {
            self.total_edit_error = None;
            self.total_edit_notice = None;
        }
    }

    fn push_confirmation_digit(&mut self, digit: u8) {
        if !self.confirming || self.reset_in_flight {
            return;
        }
        if self.confirmation_value.len() >= RESET_MAX_DIGITS {
            self.confirmation_error = Some("20 chiffres maximum sur l’afficheur.".into());
            return;
        }
        self.confirmation_value.push(char::from(b'0' + digit));
        self.confirmation_error = None;
    }

    fn backspace_confirmation(&mut self) {
        if !self.confirming || self.reset_in_flight {
            return;
        }
        self.confirmation_value.pop();
        self.confirmation_error = None;
    }

    fn apply_total_edit(&mut self) {
        if !self.allow_total_edit
            || !self.show_options()
            || self.confirming
            || self.reset_in_flight
            || self.total_edit_in_flight
        {
            return;
        }
        let total = match parse_total_edit(&self.total_edit_value) {
            Ok(total) => total,
            Err(error) => {
                self.total_edit_error = Some(error.into());
                self.total_edit_notice = None;
                return;
            }
        };
        self.total_edit_in_flight = true;
        self.total_edit_error = None;
        self.total_edit_notice = None;
        if let Err(error) = self.command_tx.send(SaveCommand::SetTotal(total)) {
            self.total_edit_in_flight = false;
            self.total_edit_error = Some(format!("Application impossible : {error}"));
        }
    }

    fn set_diagnostic_open(&mut self, open: bool) {
        if self.reset_in_flight || self.total_edit_in_flight {
            return;
        }
        if open {
            self.clear_reset_flow();
            self.pseudo_edit_error = None;
            self.pseudo_edit_notice = None;
        }
        self.diagnostic_open = open;
        self.diagnostic_error = None;
        self.diagnostic_notice = None;
    }

    fn check_startup_capture(&mut self, ctx: &egui::Context) {
        if self.startup_capture_checked {
            return;
        }
        let status = self.capture.as_ref().map(CaptureHandle::status);
        let Some(prompt) = startup_capture_prompt(status.as_ref()) else {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        };
        self.startup_capture_checked = true;
        if prompt && self.v2_ui.panel_state().open().is_none() {
            self.toggle_v2_panel(PanelKind::Settings);
            self.set_diagnostic_open(true);
            ctx.request_repaint();
        }
    }

    fn retry_capture(&mut self) {
        if !self.diagnostic_open {
            return;
        }
        self.diagnostic_error = None;
        self.diagnostic_notice = None;
        let result = match self.capture.as_mut() {
            Some(capture) => capture.retry(),
            None => Err("Capture désactivée ou indisponible.".into()),
        };
        match result {
            Ok(()) => {
                self.diagnostic_notice = Some("Réessai demandé. Le statut va s’actualiser.".into());
            }
            Err(error) => self.diagnostic_error = Some(error),
        }
    }

    fn add_manual_peer(&mut self) {
        if !self.diagnostic_open {
            return;
        }
        self.diagnostic_error = None;
        self.diagnostic_notice = None;
        let value = self.manual_peer_value.trim().to_string();
        let result = match self.network.handle.as_ref() {
            Some(handle) => handle.add_manual_peer(&value),
            None => Err(NetError::ManualPeer(
                "le runtime réseau local est indisponible".into(),
            )),
        };
        match result {
            Ok(pseudo) => {
                // Ne pas attendre le prochain intervalle de classement pour
                // rendre le pair manuel visible dans l’IHM.
                self.refresh_registry();
                self.diagnostic_notice = Some(format!(
                    "{pseudo} est ajouté pour cette session. Le pair sera interrogé à nouveau automatiquement."
                ));
            }
            Err(error) => self.diagnostic_error = Some(error.to_string()),
        }
    }

    fn apply_pseudo(&mut self) {
        if self.reset_in_flight || self.total_edit_in_flight {
            return;
        }
        self.clear_reset_flow();
        let pseudo = self.pseudo_edit_value.trim().to_string();
        let current_identity = self.network.identity.clone();
        let result = match self.network.handle.as_mut() {
            Some(handle) => handle.set_pseudo(&pseudo),
            None if self.network.persistent => crate::net::persist_offline_pseudo(
                &self.network.data_dir,
                &current_identity,
                &pseudo,
            ),
            None => crate::net::validate_identity(&current_identity, &pseudo)
                .map(|()| LocalIdentity {
                    instance_id: current_identity.instance_id.clone(),
                    pseudo: pseudo.clone(),
                })
                .map_err(|source| PseudoUpdateError {
                    source,
                    identity: current_identity.clone(),
                    persistence: PseudoPersistence::NotPersisted,
                }),
        };
        match result {
            Ok(identity) => {
                self.network.identity = identity;
                self.pseudo_edit_value = self.network.identity.pseudo.clone();
                self.pseudo_edit_error = None;
                self.pseudo_edit_notice = Some(if self.network.persistent {
                    "Pseudo enregistré dans network.json.".into()
                } else {
                    "Pseudo temporaire appliqué, mais non persisté.".into()
                });
                self.refresh_registry();
            }
            Err(error) => {
                let PseudoUpdateError {
                    source,
                    identity,
                    persistence,
                } = error;
                self.network.identity = identity;
                let has_network = self.network.handle.is_some();
                let message = match persistence {
                    PseudoPersistence::NotPersisted => format!(
                        "Pseudo non appliqué : {source}. Le pseudo demandé n'est pas persisté."
                    ),
                    PseudoPersistence::Persisted if has_network => format!(
                        "Pseudo persisté dans network.json, mais l'annonce immédiate a échoué : {source}. Les annonces périodiques pourront prendre le relais."
                    ),
                    PseudoPersistence::Persisted => format!(
                        "Pseudo confirmé dans network.json malgré l'erreur d'écriture : {source}."
                    ),
                    PseudoPersistence::Unknown => format!(
                        "État du pseudo incertain : {source}. Vérifie network.json avant de réessayer."
                    ),
                };
                if persistence != PseudoPersistence::Unknown {
                    if persistence == PseudoPersistence::Persisted {
                        self.pseudo_edit_value = self.network.identity.pseudo.clone();
                    }
                    self.refresh_registry();
                }
                self.pseudo_edit_error = Some(message);
                self.pseudo_edit_notice = None;
            }
        }
    }

    fn enter_confirmation(&mut self) {
        if !self.cover_open || self.confirming || self.total_edit_in_flight {
            return;
        }
        // Le tiroir de confirmation remplace le contenu de Paramètres ;
        // ne pas laisser le Diagnostic ouvert au-dessus de ce flux.
        self.diagnostic_open = false;
        self.diagnostic_error = None;
        self.diagnostic_notice = None;
        self.confirming = true;
        self.reset_in_flight = false;
        self.confirmation_value.clear();
        self.confirmation_error = None;
    }

    fn confirm_reset(&mut self) {
        if self.reset_in_flight || !self.confirming {
            return;
        }
        // La capture native reste active et compte ce clic comme tous les autres.
        // L'IHM ne l'ajoute jamais une seconde fois : elle compare la saisie au
        // total partagé vivant au moment où CONFIRMER est traité.
        let current_total = self.shared.view().virtual_clicks;
        if !confirmation_matches(&self.confirmation_value, current_total) {
            self.confirmation_error =
                Some("Valeur incorrecte. Utilise BACKSPACE ou referme le couvercle.".into());
            return;
        }
        self.reset_in_flight = true;
        self.confirmation_error = None;
        if let Err(error) = self.command_tx.send(SaveCommand::Reset {
            expected_virtual: current_total,
        }) {
            self.reset_in_flight = false;
            self.confirmation_error = Some(format!("Reset impossible : {error}"));
        }
    }

    fn sync_total_from_shared(&mut self) {
        let view = self.shared.view();
        // Les clés contiennent déjà l'époque, la génération et la révision.
        // Les conserver pendant un rollback évite de rejouer un ancien son si
        // l'ancienne époque redevient valide.
        self.total = view.virtual_clicks;
        self.current_badge = view.current_badge;
        self.badge_key = badge_animation_key_for_index(view.current_badge);
        self.owned_badges = inventory_view::owned_badges(&view.inventory);
    }

    fn advance_domain_time(&mut self) {
        match self.shared.advance_time() {
            Ok(published) => {
                if let Some(error) = published.projection_error {
                    self.warning = Some(format!("Projection réseau non actualisée : {error}"));
                }
                self.handle_domain_events(published.value.events);
            }
            Err(error) => self.status = Some(format!("Horloge du taux impossible : {error}")),
        }
    }

    fn refresh_registry(&mut self) {
        match registry_with_local_fallback(&self.shared, &self.network) {
            Ok((registry, warning)) => {
                self.registry = registry;
                if let Some(warning) = warning {
                    self.warning = Some(warning);
                }
            }
            Err(error) => self.warning = Some(error),
        }
    }

    fn handle_domain_events(&mut self, envelopes: Vec<crate::core::v2::EventEnvelope>) {
        for envelope in envelopes {
            if !self.shared.validate_event(&envelope) {
                continue;
            }
            let crate::core::v2::EventEnvelope {
                epoch,
                generation,
                revision,
                event,
                ..
            } = envelope;
            match event {
                DomainEvent::BadgeSound {
                    badge_index,
                    rarity,
                    ..
                } => {
                    let key = SoundKey {
                        epoch,
                        generation,
                        revision,
                        badge_index,
                    };
                    if self.played_sounds.insert(key) {
                        self.audio.play_tier(rarity);
                    }
                }
                DomainEvent::Reset { .. } => {
                    // Cet événement n'est publié qu'après une persistance réussie.
                    // Un rollback ne publie donc pas de Reset et conserve les clés
                    // de l'ancienne époque. Après un Reset réel, seules les clés de
                    // la nouvelle époque peuvent encore dédupliquer ses événements.
                    self.played_sounds
                        .retain(|key| key.epoch == epoch && key.generation == generation);
                }
                _ => {}
            }
        }
    }

    fn handle_reset_finished(&mut self, result: Result<Vec<String>, String>) {
        self.reset_in_flight = false;
        match result {
            Ok(warnings) => {
                self.sync_total_from_shared();
                self.warning = if warnings.is_empty() {
                    None
                } else {
                    Some(warnings.join(" ; "))
                };
                self.status = None;
                // Le Reset réussi ferme Options, ce qui arrête également l'alarme.
                self.close_options();
            }
            Err(error) => {
                self.confirmation_error = Some(format!("Reset impossible : {error}"));
            }
        }
    }

    fn handle_total_set_finished(&mut self, result: Result<(), String>) {
        self.total_edit_in_flight = false;
        match result {
            Ok(()) => {
                // Lire le total vivant après l'écriture, pas une ancienne valeur
                // transportée par l'événement : le clic Appliquer peut avoir
                // déjà incrémenté le compteur entre-temps.
                self.sync_total_from_shared();
                self.total_edit_value = self.total.to_string();
                self.total_edit_error = None;
                self.total_edit_notice =
                    Some("Total virtuel appliqué dans le domaine V2 et sauvegardé.".into());
                self.status = None;
            }
            Err(error) => {
                self.total_edit_error = Some(format!("Sauvegarde impossible : {error}"));
                self.total_edit_notice = None;
            }
        }
    }

    fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::DomainEvents(envelopes) => self.handle_domain_events(envelopes),
            AppEvent::CounterFailed(error) => self.status = Some(error),
            AppEvent::CaptureStopped(error) => {
                // Le backend publie aussi l'erreur dans CaptureStatus. Si le
                // Diagnostic est ouvert, l'afficher immédiatement sans jamais
                // la propager au widget principal.
                if self.diagnostic_open {
                    self.diagnostic_error = Some(error);
                    self.diagnostic_notice = None;
                }
            }
            AppEvent::SaveFailed(error) => self.status = Some(error),
            AppEvent::SaveCompleted => {}
            AppEvent::SaveWarning(error) | AppEvent::NetworkWarning(error) => {
                self.warning = Some(error);
            }
            AppEvent::ResetFinished(result) => self.handle_reset_finished(result),
            AppEvent::TotalSetFinished(result) => self.handle_total_set_finished(result),
        }
    }

    fn drain_events(&mut self) -> bool {
        let mut received = false;
        loop {
            match self.events.try_recv() {
                Ok(event) => {
                    received = true;
                    self.handle_event(event);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.status = Some("Le canal d’événements est fermé.".into());
                    break;
                }
            }
        }
        if received {
            // Une seule projection et une seule copie d'inventaire après le drain.
            self.sync_total_from_shared();
        }
        received
    }

    fn configure_viewport_once(&mut self, ctx: &egui::Context) {
        if self.viewport_configured {
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(with_shadow_margins(
            COMPACT_SIZE,
        )));
        ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(with_shadow_margins(
            Vec2::new(NORMAL_SIZE.x, NORMAL_SIZE.y + SETTINGS_CONFIRM_SIZE.y),
        )));
        // Synchroniser le niveau natif après la création de la viewport évite
        // de conserver un état visuel différent du niveau réellement appliqué.
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(window_level(
            self.always_on_top,
        )));
        self.viewport_configured = true;
    }

    fn position_once(&mut self, ctx: &egui::Context, native: Layout) {
        if self.positioned || !self.viewport_configured || self.native_wayland {
            return;
        }
        let monitor_size = ctx.input(|input| input.viewport().monitor_size);
        if let Some(monitor_size) = monitor_size {
            let initial = Layout::compute(1.0, false);
            // Conserver les 16 px entre le compteur visible et les bords de
            // l'écran. La marge transparente peut dépasser de l'écran.
            let position = initial_viewport_origin(monitor_size, initial)
                - (native.main_offset - initial.main_offset);
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(position));
            self.positioned = true;
        }
    }

    fn capture_main_anchor(&mut self, ctx: &egui::Context) {
        if self.native_wayland {
            return;
        }
        let Some(layout) = self.applied_layout else {
            return;
        };
        let Some(rect) = viewport_rect(ctx) else {
            return;
        };
        let origin = pointer_frame::canvas_origin(ctx.screen_rect(), layout.viewport_size);
        let main = main_rect_at(rect.min + Vec2::new(origin.x, origin.y), layout);
        self.main_anchor = Some(MainAnchor {
            center_x: main.center().x,
            bottom_y: main.bottom(),
        });
    }

    fn sync_viewport(&mut self, ctx: &egui::Context, layout: Layout) {
        let previous = self.applied_layout;
        let now = ctx.input(|input| input.time);
        // Un changement de panneau peut conserver la même destination logique
        // tout en changeant de hauteur. Dans ce cas, aucun changement de cible
        // d'animation ne capture l'ancre : on la capture ici avant le resize.
        if previous != Some(layout) && self.main_anchor.is_none() {
            self.capture_main_anchor(ctx);
        }
        if previous.map(|value| value.viewport_size) != Some(layout.viewport_size) {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(layout.viewport_size));
            ctx.request_repaint();
        }
        let mut position_command_sent = false;
        if !self.native_wayland && previous != Some(layout) {
            if let Some(anchor) = self.main_anchor {
                let target = viewport_origin(anchor, layout);
                if self.pending_viewport_origin != Some(target) {
                    self.pending_viewport_started_at = Some(now);
                }
                self.pending_viewport_origin = Some(target);
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target));
                position_command_sent = true;
            }
        }
        let target_to_check = if position_command_sent {
            None
        } else {
            self.pending_viewport_origin
        };
        if let Some(target) = target_to_check {
            let origin_reached =
                viewport_rect(ctx).is_some_and(|rect| (rect.min - target).length() <= 2.0);
            let size_reached = ctx.input(|input| {
                input
                    .viewport()
                    .inner_rect
                    .is_some_and(|rect| (rect.size() - layout.viewport_size).length() <= 1.0)
            });
            // Une commande ignorée ne doit laisser ni compensation ni réveil
            // de rendu actif indéfiniment.
            let timed_out = viewport_command_timed_out(self.pending_viewport_started_at, now);
            if timed_out || (origin_reached && size_reached) {
                self.pending_viewport_origin = None;
                self.pending_viewport_started_at = None;
            }
        }
        self.applied_layout = Some(layout);
    }

    fn toggle_v2_panel(&mut self, kind: PanelKind) {
        if self.total_edit_in_flight || self.reset_in_flight {
            return;
        }
        // Coupe, coffre ou roue : l'action demandée est exécutée après l'annulation
        // de la confirmation, jamais à la place d'une validation du Reset.
        self.cancel_confirmation_for_outside_action();
        self.diagnostic_open = false;
        let mode = match self.mode {
            DisplayMode::Compact => WidgetMode::Compact,
            DisplayMode::Normal => WidgetMode::Normal,
        };
        if self.v2_ui.mode() != mode {
            self.v2_ui.set_mode(mode);
        }
        if kind == PanelKind::Settings && self.show_options() {
            self.close_options();
            return;
        }
        if self.settings_displayed() {
            self.close_options();
        }
        if kind == PanelKind::Settings && self.allow_total_edit {
            // Instantané du total vivant à l'ouverture. La capture native reste
            // active, y compris dans le mode admin et pendant Reset.
            self.sync_total_from_shared();
            self.total_edit_value = self.total.to_string();
            self.total_edit_error = None;
            self.total_edit_notice = None;
        }
        let _ = self.v2_ui.request_panel(kind);
    }

    fn apply_actions(&mut self, ctx: &egui::Context, actions: InterfaceActions) {
        let start = actions.start_drag && !self.native_wayland;
        #[cfg(target_os = "linux")]
        let handled = self.surface.drag(ctx, start);
        #[cfg(not(target_os = "linux"))]
        let handled = false;
        if start {
            self.cancel_confirmation_for_outside_action();
            // Le déplacement manuel devient la nouvelle référence : ne pas
            // compenser une ancienne cible pendant le glissement natif.
            self.pending_viewport_origin = None;
            self.pending_viewport_started_at = None;
            self.main_anchor = None;
            if !handled {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }
        if actions.apply_pseudo {
            self.apply_pseudo();
        }
        if actions.open_diagnostic {
            self.set_diagnostic_open(true);
        }
        if actions.close_diagnostic {
            self.set_diagnostic_open(false);
        }
        if actions.retry_capture {
            self.retry_capture();
        }
        if let (Some(choice), Some(handle)) = (actions.interface, &self.network.handle) {
            handle.select_interface(choice);
        }
        if actions.add_manual_peer {
            self.add_manual_peer();
        }
        if actions.toggle_ranking {
            self.toggle_v2_panel(PanelKind::Ranking);
        }
        if actions.toggle_inventory {
            self.toggle_v2_panel(PanelKind::Inventory);
        }
        if actions.toggle_options {
            // La roue ferme aussi les Paramètres pendant la confirmation.
            self.toggle_v2_panel(PanelKind::Settings);
        }
        if actions.close_options {
            self.close_options();
        }
        if let Some(mode) = actions.mode {
            if !self.total_edit_in_flight && !self.reset_in_flight {
                self.cancel_confirmation_for_outside_action();
                if mode != self.mode {
                    self.mode = mode;
                    self.v2_ui.set_mode(match mode {
                        DisplayMode::Compact => WidgetMode::Compact,
                        DisplayMode::Normal => WidgetMode::Normal,
                    });
                }
            }
        }
        if let Some(always_on_top) = actions.always_on_top {
            if !self.total_edit_in_flight && !self.reset_in_flight {
                self.cancel_confirmation_for_outside_action();
                self.always_on_top = always_on_top;
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(window_level(always_on_top)));
            }
        }
        if let Some(enabled) = actions.tier_sounds {
            if !self.total_edit_in_flight && !self.reset_in_flight {
                self.cancel_confirmation_for_outside_action();
                self.audio.set_tier_enabled(enabled);
            }
        }
        if actions.toggle_cover && !self.reset_in_flight && !self.total_edit_in_flight {
            if self.confirming {
                self.clear_reset_flow();
            } else {
                let open = !self.cover_open;
                self.set_cover_open(open);
            }
        }
        if actions.request_reset && !self.total_edit_in_flight {
            self.enter_confirmation();
        }
        if actions.cancel_reset && !self.reset_in_flight && !self.total_edit_in_flight {
            self.clear_reset_flow();
        }
        if let Some(digit) = actions.reset_digit {
            self.push_confirmation_digit(digit);
        }
        if actions.reset_backspace {
            self.backspace_confirmation();
        }
        if actions.confirm_reset && !self.reset_in_flight && !self.total_edit_in_flight {
            self.confirm_reset();
        }
        if actions.apply_total {
            self.apply_total_edit();
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn show_interface(
        &mut self,
        ctx: &egui::Context,
        layout: Layout,
        options_animation: f32,
        settings_animation: f32,
        panel_animation: f32,
        reset_tray_animation: f32,
        cover_linear: f32,
        toggle_animation: f32,
        tier_sounds_animation: f32,
        badge_animation: f32,
        now: f64,
        elapsed: Duration,
    ) {
        let origin = pointer_frame::canvas_origin(ctx.screen_rect(), layout.viewport_size);
        let main_rect = main_rect_at(origin, layout);
        let panel_rect = panel_rect_at(origin, layout, panel_animation);
        let status = self.status.as_deref().or(self.warning.as_deref());
        let visible_rows =
            ranking_view::visible_rows(&self.registry, self.network.network_available());
        let rank = visible_rows
            .iter()
            .find(|row| row.is_self)
            .map(|row| (row.rank, visible_rows.len()));
        let side = if layout.panel_offset.y > layout.main_offset.y {
            PanelSide::Below
        } else {
            PanelSide::Above
        };
        let main_view = MainView {
            side,
            total: self.total,
            current_badge: self.current_badge,
            status,
            badge_textures: &self.badge_textures,
            compact: self.mode == DisplayMode::Compact,
            options_animation,
            settings_animation,
            settings_open: settings_panel_selected(self.v2_ui.panel_state().destination()),
            options_locked: options_are_locked(self.reset_in_flight, self.total_edit_in_flight),
            badge_animation,
            now,
            native_wayland: self.native_wayland,
            inventory_non_empty: !self.owned_badges.is_empty(),
            rank,
            ranking_open: self.v2_ui.panel_state().destination() == Some(PanelKind::Ranking),
            inventory_open: self.v2_ui.panel_state().destination() == Some(PanelKind::Inventory),
        };
        let pulse = ((now * std::f32::consts::TAU as f64 / 1.15).sin() as f32 + 1.0) * 0.5;
        let settings_view = SettingsView {
            mode: self.mode,
            always_on_top: self.always_on_top,
            toggle_animation,
            tier_sounds: self.audio.tier_enabled(),
            tier_sounds_animation,
            cover_open: self.cover_open,
            cover_angle: rendering::COVER_ANGLE_DEGREES * rendering::cover_ease(cover_linear),
            confirming: self.confirming,
            reset_in_flight: self.reset_in_flight,
            pulse,
            native_wayland: self.native_wayland,
            allow_total_edit: self.allow_total_edit,
            total_edit_in_flight: self.total_edit_in_flight,
        };
        let confirmation_error = self.confirmation_error.as_deref();
        let mut total_edit_value = self.total_edit_value.clone();
        let total_edit_error = self.total_edit_error.as_deref();
        let total_edit_notice = self.total_edit_notice.as_deref();
        let mut actions = InterfaceActions::default();
        let displayed_panel = self.v2_ui.panel_state().displayed();
        let switching_from_reset = matches!(
            self.v2_ui.panel_state().destination(),
            Some(PanelKind::Ranking) | Some(PanelKind::Inventory)
        );
        let mut pseudo_edit_value = self.pseudo_edit_value.clone();
        let pseudo_edit_error = self.pseudo_edit_error.as_deref();
        let pseudo_edit_notice = self.pseudo_edit_notice.as_deref();
        let mut manual_peer_value = self.manual_peer_value.clone();
        let diagnostic_error = self.diagnostic_error.as_deref();
        let diagnostic_notice = self.diagnostic_notice.as_deref();
        let diagnostic_capture = if self.diagnostic_open {
            self.capture.as_ref().map(CaptureHandle::status)
        } else {
            None
        };
        let diagnostic_network = if self.diagnostic_open {
            self.network.diagnostic()
        } else {
            None
        };

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                // Ne jamais peindre dans la taille cible avant que le backend
                // l'ait réellement appliquée à la viewport native.
                ui.set_clip_rect(ctx.screen_rect());
                if layout.panel_present {
                    let screen = ui.clip_rect();
                    let mut clip = screen;
                    if side == PanelSide::Below {
                        clip.min.y = clip.min.y.max(main_rect.bottom());
                    } else {
                        clip.max.y = clip.max.y.min(main_rect.top());
                    }
                    ui.set_clip_rect(clip);
                    if displayed_panel == Some(PanelKind::Settings) && self.diagnostic_open {
                        let view = DiagnosticView {
                            capture: diagnostic_capture,
                            network: diagnostic_network,
                            manual_peer_value: &mut manual_peer_value,
                            diagnostic_error,
                            diagnostic_notice,
                            native_wayland: self.native_wayland,
                        };
                        let diagnostic_actions = ui
                            .scope(|ui| {
                                ui.set_opacity(panel_animation.clamp(0.0, 1.0));
                                diagnostic::show_diagnostic_ui(ui, panel_rect, view, side)
                            })
                            .inner;
                        actions.merge(diagnostic_actions);
                    } else if matches!(
                        displayed_panel,
                        Some(PanelKind::Ranking) | Some(PanelKind::Inventory)
                    ) {
                        let frame = V2Frame {
                            side,
                            snapshot: &self.registry,
                            owned_badges: &self.owned_badges,
                            textures: &self.badge_textures,
                            network_available: self.network.network_available(),
                            elapsed,
                        };
                        let v2_ui = &mut self.v2_ui;
                        ui.scope(|ui| {
                            ui.set_opacity(panel_animation.clamp(0.0, 1.0));
                            ui.allocate_ui_at_rect(panel_rect, |ui| {
                                v2_ui.show(ui, &frame);
                            });
                        });
                    } else if displayed_panel == Some(PanelKind::Settings) {
                        let settings_actions = ui
                            .scope(|ui| {
                                ui.set_opacity(panel_animation.clamp(0.0, 1.0));
                                let mut settings = show_settings_ui(
                                    ui,
                                    panel_rect,
                                    settings_view,
                                    &self.renderer,
                                    side,
                                );
                                settings.apply_pseudo = show_pseudo_row(
                                    ui,
                                    panel_rect,
                                    &mut pseudo_edit_value,
                                    pseudo_edit_error,
                                    pseudo_edit_notice,
                                    settings_view.interaction_locked(),
                                );
                                settings
                            })
                            .inner;
                        actions.merge(settings_actions);
                        if settings_view.allow_total_edit
                            && !self.confirming
                            && !self.cover_open
                            && reset_tray_animation <= 0.001
                        {
                            let total_edit_actions = ui
                                .scope(|ui| {
                                    ui.set_opacity(panel_animation.clamp(0.0, 1.0));
                                    show_total_edit_ui(
                                        ui,
                                        panel_rect,
                                        TotalEditView {
                                            value: &mut total_edit_value,
                                            error: total_edit_error,
                                            notice: total_edit_notice,
                                            in_flight: self.total_edit_in_flight,
                                        },
                                    )
                                })
                                .inner;
                            actions.merge(total_edit_actions);
                        }
                    }
                    ui.set_clip_rect(screen);
                }
                let main_actions = show_main_ui(ui, main_rect, main_view);
                actions.merge(main_actions);
                if reset_tray_animation > 0.0
                    && displayed_panel == Some(PanelKind::Settings)
                    && !self.diagnostic_open
                    && !switching_from_reset
                {
                    let confirmation_actions = ui
                        .scope(|ui| {
                            let clip_rect = ui.clip_rect().intersect(panel_rect);
                            ui.set_clip_rect(clip_rect);
                            ui.set_opacity(
                                (reset_tray_animation * panel_animation).clamp(0.0, 1.0),
                            );
                            show_reset_tray_ui(
                                ui,
                                panel_rect,
                                &self.confirmation_value,
                                confirmation_error,
                                self.reset_in_flight,
                                self.confirming,
                                reset_tray_animation,
                            )
                        })
                        .inner;
                    actions.merge(confirmation_actions);
                }
            });

        if total_edit_value != self.total_edit_value {
            self.total_edit_error = None;
            self.total_edit_notice = None;
        }
        self.total_edit_value = total_edit_value;
        if pseudo_edit_value != self.pseudo_edit_value {
            self.pseudo_edit_error = None;
            self.pseudo_edit_notice = None;
        }
        self.pseudo_edit_value = pseudo_edit_value;
        if manual_peer_value != self.manual_peer_value {
            self.diagnostic_error = None;
            self.diagnostic_notice = None;
        }
        self.manual_peer_value = manual_peer_value;
        self.apply_actions(ctx, actions);
    }
}

impl eframe::App for ClickerApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        self.pointer_frame
            .reconcile(input, self.pending_viewport_origin.is_some());
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let frame_now = ctx.input(|input| input.time);
        let elapsed = self.last_update_time.map_or(Duration::ZERO, |previous| {
            Duration::from_secs_f64((frame_now - previous).max(0.0))
        });
        self.last_update_time = Some(frame_now);
        let had_events = self.drain_events();
        self.v2_ui.advance(elapsed);
        self.check_startup_capture(ctx);

        if interval_elapsed(self.last_domain_sync, frame_now, DOMAIN_SYNC_INTERVAL) {
            self.advance_domain_time();
            self.sync_total_from_shared();
            self.last_domain_sync = Some(frame_now);
        }
        let registry_interval = if self.v2_ui.ranking_polling_open() {
            REGISTRY_SYNC_OPEN
        } else {
            REGISTRY_SYNC_CLOSED
        };
        if had_events || interval_elapsed(self.last_registry_sync, frame_now, registry_interval) {
            self.refresh_registry();
            self.last_registry_sync = Some(frame_now);
        }

        if ctx.input(|input| input.key_pressed(egui::Key::Escape))
            && !self.reset_in_flight
            && !self.total_edit_in_flight
        {
            if self.diagnostic_open {
                self.set_diagnostic_open(false);
            } else {
                let settings_was_open = self.show_options();
                if self.v2_ui.escape() && settings_was_open {
                    self.close_options();
                }
            }
        }
        self.configure_viewport_once(ctx);

        let displayed_panel = self.v2_ui.panel_state().displayed();
        // Le widget suit la destination pour ne jamais repasser à l'état fermé
        // pendant CloseThenOpen. Le contenu suit open() pour conserver sa
        // fermeture de 180 ms, puis l'ouverture du panneau demandé.
        let options_target = self.v2_ui.panel_state().destination().is_some();
        let settings_target = settings_panel_selected(self.v2_ui.panel_state().destination());
        let panel_target = self.v2_ui.panel_state().open().is_some();
        let reset_target = self.confirming;
        if options_target != self.last_options_target
            || reset_target != self.last_reset_target
            || self.mode != self.last_mode
        {
            self.capture_main_anchor(ctx);
            self.last_options_target = options_target;
            self.last_reset_target = reset_target;
            self.last_mode = self.mode;
        }

        let options_linear = ctx.animate_bool_with_time(
            Id::new("v03_options_panel"),
            options_target,
            PANEL_ANIMATION_SECONDS,
        );
        let options_animation = rendering::css_ease(options_linear);
        // La roue suit uniquement les Paramètres, pas l'ouverture d'un autre panneau.
        let settings_linear = ctx.animate_bool_with_time(
            Id::new("v03_settings_gear"),
            settings_target,
            PANEL_ANIMATION_SECONDS,
        );
        let settings_animation = rendering::css_ease(settings_linear);
        let panel_linear = ctx.animate_bool_with_time(
            Id::new("v03_panel_content"),
            panel_target,
            PANEL_ANIMATION_SECONDS,
        );
        let panel_animation = rendering::css_ease(panel_linear);
        let reset_tray_linear = ctx.animate_bool_with_time(
            Id::new("v04_reset_tray"),
            reset_target,
            RESET_TRAY_ANIMATION_SECONDS,
        );
        let reset_tray_animation = rendering::reset_tray_ease(reset_tray_linear);
        let mode_target = self.mode == DisplayMode::Normal;
        let mode_linear = ctx.animate_bool_with_time(
            Id::new("v03_display_mode"),
            mode_target,
            MODE_ANIMATION_SECONDS,
        );
        let mode_animation = rendering::css_ease(mode_linear);
        let cover_linear = ctx.animate_bool_with_time(
            Id::new("v03_reset_cover"),
            self.cover_open,
            rendering::COVER_ANIMATION_SECONDS,
        );
        let toggle_linear = ctx.animate_bool_with_time(
            Id::new("v03_always_on_top"),
            self.always_on_top,
            TOGGLE_ANIMATION_SECONDS,
        );
        let toggle_animation = rendering::css_ease(toggle_linear);
        let tier_sounds_linear = ctx.animate_bool_with_time(
            Id::new("v03_tier_sounds"),
            self.audio.tier_enabled(),
            TOGGLE_ANIMATION_SECONDS,
        );
        let tier_sounds_animation = rendering::css_ease(tier_sounds_linear);
        let panel_present = displayed_panel.is_some()
            && (options_target || options_linear > 0.0 || panel_linear > 0.0);
        let layout = match displayed_panel {
            Some(PanelKind::Ranking) => {
                let rows =
                    ranking_view::visible_rows(&self.registry, self.network.network_available());
                Layout::compute_with_panel_height(
                    mode_animation,
                    panel_present,
                    ranking_view::ranking_panel_height(rows.len()),
                )
            }
            Some(PanelKind::Inventory) => Layout::compute_with_panel_height(
                mode_animation,
                panel_present,
                inventory_view::inventory_panel_height(
                    self.owned_badges.len(),
                    self.v2_ui.panel_state().badge_detail().is_some(),
                ),
            ),
            Some(PanelKind::Settings) => {
                Layout::compute_with_reset(mode_animation, panel_present, reset_tray_animation)
            }
            None => Layout::compute_with_panel_height(mode_animation, false, 0.0),
        };
        #[cfg(target_os = "linux")]
        let layout = self.surface.shifted(ctx, layout);
        let fixed = !self.native_wayland && self.surface.synchronize(ctx, frame, layout);
        let native = surface::native_layout(layout, fixed);
        self.position_once(ctx, native);
        self.sync_viewport(ctx, native);

        let now = frame_now;
        if self.rendered_badge_key != self.badge_key {
            self.rendered_badge_key = self.badge_key;
            self.badge_started_at = Some(now);
        }
        let badge_animation = self
            .badge_started_at
            .map(|started| {
                ((now - started) as f32 / BADGE_ANIMATION_SECONDS as f32).clamp(0.0, 1.0)
            })
            .unwrap_or(0.0);

        self.show_interface(
            ctx,
            layout,
            options_animation,
            settings_animation,
            panel_animation,
            reset_tray_animation,
            cover_linear,
            toggle_animation,
            tier_sounds_animation,
            badge_animation,
            now,
            elapsed,
        );

        let options_settled = options_linear == if options_target { 1.0 } else { 0.0 };
        let settings_settled = settings_linear == if settings_target { 1.0 } else { 0.0 };
        let panel_settled = panel_linear == if panel_target { 1.0 } else { 0.0 };
        let reset_settled = reset_tray_linear == if reset_target { 1.0 } else { 0.0 };
        let mode_settled = mode_linear == if mode_target { 1.0 } else { 0.0 };
        if options_settled && panel_settled && reset_settled && mode_settled {
            self.main_anchor = None;
        }

        let badge_animating = self
            .badge_started_at
            .is_some_and(|started| now - started < BADGE_ANIMATION_SECONDS);
        let beacon_animating = self.cover_open;
        let fast_animation = !options_settled
            || !settings_settled
            || !panel_settled
            || !reset_settled
            || !mode_settled
            || self.pending_viewport_origin.is_some()
            || badge_animating
            || beacon_animating;
        let halo_animating = self
            .current_badge
            .is_some_and(|index| BADGES[index].rarity != BadgeRarity::Classic);
        if let Some(handle) = self.network.handle.as_ref() {
            handle.set_panel_open(self.v2_ui.ranking_polling_open());
        }
        #[cfg(target_os = "linux")]
        {
            static MEASURE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *MEASURE.get_or_init(|| std::env::var_os("IWD_MEASURE_IDLE").is_some()) {
                eprintln!("IWD_FRAME_READY");
            }
        }
        ctx.request_repaint_after(repaint::delay(
            [cover_linear, toggle_linear, tier_sounds_linear],
            fast_animation,
            halo_animating,
            self.v2_ui.ranking_polling_open() || self.diagnostic_open,
        ));
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        if let Some(gl) = gl {
            rendering::lock_renderer(&self.renderer).destroy(gl);
        }
    }
}

impl Drop for ClickerApp {
    fn drop(&mut self) {
        if let Some(capture) = self.capture.as_mut() {
            capture.shutdown();
        }
        self.saver.shutdown();
        if let Some(network) = self.network.handle.as_mut() {
            network.shutdown();
        }
    }
}

fn show_main_ui(ui: &mut egui::Ui, main_rect: Rect, view: MainView<'_>) -> InterfaceActions {
    let mut actions = InterfaceActions::default();
    let compact = view.compact;
    let rounding = view.side.counter(20.0, view.options_animation);
    let border = if view.options_animation > 0.001 {
        alpha(PINK, 136)
    } else {
        PINK
    };
    paint_control_shadow(
        ui,
        main_rect,
        rounding,
        alpha(Color32::BLACK, 0x77),
        42.0,
        Vec2::new(0.0, 18.0),
    );
    paint_control_shadow(ui, main_rect, rounding, alpha(PINK, 0x18), 24.0, Vec2::ZERO);
    paint_gradient_rect(
        ui,
        main_rect,
        rounding,
        145.0,
        &[
            GradientStop {
                at: 0.0,
                color: NAVY,
            },
            GradientStop {
                at: 1.0,
                color: INK,
            },
        ],
        Some(RadialGradient {
            center_x: 0.90,
            center_y: 0.0,
            radius: 0.42,
            color: alpha(PINK, 0x1c),
        }),
        Stroke::new(1.0_f32, border),
    );

    let drag_rects = if compact {
        vec![Rect::from_min_size(
            main_rect.min,
            Vec2::new(
                (main_rect.width() - GEAR_SIZE - 12.0).max(0.0),
                main_rect.height(),
            ),
        )]
    } else {
        normal_drag_rects(
            main_rect,
            view.current_badge.is_some(),
            view.inventory_non_empty,
        )
    };
    let drag_sense = if view.native_wayland {
        Sense::hover()
    } else {
        Sense::drag()
    };
    for (index, drag_rect) in drag_rects.into_iter().enumerate() {
        let drag_response = ui.interact(drag_rect, Id::new(("v03_main_drag", index)), drag_sense);
        if drag_response.hovered() && !view.native_wayland {
            ui.ctx()
                .output_mut(|output| output.cursor_icon = CursorIcon::Grab);
        }
        actions.start_drag |= drag_response.drag_started() && !view.native_wayland;
    }

    if compact {
        show_compact_counter(ui, main_rect, rounding, view, &mut actions);
    } else {
        show_normal_counter(ui, main_rect, rounding, view, &mut actions);
    }
    actions
}

struct CompactLayout {
    badge_rect: Option<Rect>,
    gear_rect: Rect,
    rank_rect: Rect,
    text_rect: Rect,
}

fn compact_layout(main_rect: Rect, has_badge: bool) -> CompactLayout {
    let badge_rect = if has_badge {
        Some(Rect::from_center_size(
            Pos2::new(
                main_rect.left() + 1.0 + COMPACT_BADGE_PADDING + COMPACT_BADGE_SIZE * 0.5,
                main_rect.center().y,
            ),
            Vec2::splat(COMPACT_BADGE_SIZE),
        ))
    } else {
        None
    };
    let gear_padding = if has_badge {
        COMPACT_BADGE_PADDING
    } else {
        COMPACT_PADDING_RIGHT
    };
    let gear_rect = Rect::from_center_size(
        Pos2::new(
            main_rect.right() - 1.0 - gear_padding - GEAR_SIZE * 0.5,
            main_rect.center().y,
        ),
        Vec2::splat(GEAR_SIZE),
    );
    let rank_rect = Rect::from_center_size(
        Pos2::new(
            gear_rect.left() - COMPACT_RANK_GEAR_GAP - COMPACT_RANK_WIDTH * 0.5,
            gear_rect.center().y,
        ),
        Vec2::new(COMPACT_RANK_WIDTH, COMPACT_RANK_HEIGHT),
    );
    let content_gap = if has_badge {
        COMPACT_BADGE_GAP
    } else {
        COMPACT_CONTENT_GAP
    };
    let text_right = rank_rect.left() - COMPACT_RANK_TEXT_GAP;
    let text_left = badge_rect.map_or(main_rect.left() + 1.0 + COMPACT_PADDING_LEFT, |rect| {
        rect.right() + content_gap
    });
    let text_rect = Rect::from_min_max(
        Pos2::new(text_left, main_rect.top()),
        Pos2::new(text_right, main_rect.bottom()),
    );
    CompactLayout {
        badge_rect,
        gear_rect,
        rank_rect,
        text_rect,
    }
}

fn show_compact_counter(
    ui: &mut egui::Ui,
    main_rect: Rect,
    rounding: Rounding,
    view: MainView<'_>,
    actions: &mut InterfaceActions,
) {
    let badge_index = view.current_badge;
    let badge = badge_index.map(|index| &BADGES[index]);
    let layout = compact_layout(main_rect, badge.is_some());
    let badge_rect = layout.badge_rect;
    if let (Some(badge), Some(rect)) = (badge, badge_rect) {
        paint_badge_halo(
            ui,
            main_rect,
            rounding,
            rect,
            badge,
            view.now,
            view.badge_animation,
        );
    }

    let formatted = format_total(view.total);
    let available_width = layout.text_rect.width().max(0.0);
    let font_size = fitted_font_size(ui, &formatted, available_width, 44.0);

    if let (Some(index), Some(rect)) = (badge_index, badge_rect) {
        paint_badge(
            ui,
            rect,
            view.badge_textures.get(index, true),
            view.badge_animation,
        );
    }
    paint_fitted_total(ui, layout.text_rect, &formatted, font_size);
    if let Some(message) = view.status {
        ui.interact(
            layout.text_rect,
            Id::new("v03_compact_status"),
            Sense::hover(),
        )
        .on_hover_text(message);
    }
    show_gear(
        ui,
        layout.gear_rect,
        view.settings_animation,
        view.settings_open,
        view.options_locked,
        &mut actions.toggle_options,
    );
    let rank = view
        .rank
        .map_or_else(|| "-".into(), |(rank, count)| format!("{rank}/{count}"));
    paint_text(
        ui,
        layout.rank_rect.center(),
        egui::Align2::CENTER_CENTER,
        &rank,
        9.0,
        700,
        HAIR,
        0.0,
    );
}

fn normal_header_rect(main_rect: Rect, has_badge: bool) -> Rect {
    let height = if has_badge {
        NORMAL_BADGE_HEADER_HEIGHT
    } else {
        NORMAL_HEADER_HEIGHT
    };
    Rect::from_min_size(main_rect.min, Vec2::new(main_rect.width(), height))
}

fn normal_gear_rect(main_rect: Rect, has_badge: bool) -> Rect {
    let header_rect = normal_header_rect(main_rect, has_badge);
    let gear_margin = if has_badge { 20.0 } else { 16.0 };
    Rect::from_center_size(
        Pos2::new(
            header_rect.right() - gear_margin - GEAR_SIZE * 0.5,
            header_rect.center().y,
        ),
        Vec2::splat(GEAR_SIZE),
    )
}

fn normal_trophy_rect(main_rect: Rect, has_badge: bool) -> Rect {
    let gear = normal_gear_rect(main_rect, has_badge);
    Rect::from_center_size(
        Pos2::new(gear.left() - 8.0 - 17.0, gear.center().y),
        Vec2::splat(34.0),
    )
}

fn normal_logo_rect(main_rect: Rect, has_badge: bool) -> Rect {
    let header = normal_header_rect(main_rect, has_badge);
    Rect::from_center_size(
        Pos2::new(header.left() + 12.0 + 26.0, header.center().y),
        Vec2::new(52.0, 34.0),
    )
}

fn normal_bag_rect(main_rect: Rect, has_badge: bool) -> Rect {
    let header = normal_header_rect(main_rect, has_badge);
    let logo = normal_logo_rect(main_rect, has_badge);
    Rect::from_center_size(
        Pos2::new(logo.right() + 8.0 + 17.0, header.center().y),
        Vec2::splat(34.0),
    )
}

fn normal_rank_rect(main_rect: Rect, has_badge: bool) -> Rect {
    let header = normal_header_rect(main_rect, has_badge);
    let trophy = normal_trophy_rect(main_rect, has_badge);
    Rect::from_min_size(
        Pos2::new(
            (trophy.left() - 8.0 - 58.0).max(header.left()),
            header.center().y - 12.0,
        ),
        Vec2::new(58.0, 24.0),
    )
}

fn normal_drag_rects(main_rect: Rect, has_badge: bool, inventory_non_empty: bool) -> Vec<Rect> {
    let header = normal_header_rect(main_rect, has_badge);
    let rank = normal_rank_rect(main_rect, has_badge);
    let right = (rank.left() - 8.0).max(header.left());
    if !inventory_non_empty {
        // Logo et espace flexible restent prenables sans coffre d'inventaire.
        return vec![Rect::from_min_max(
            header.min,
            Pos2::new(right, header.bottom()),
        )];
    }

    // Le coffre est à gauche, juste après le logo. Deux zones de glissement
    // contiguës évitent tout chevauchement avec lui et les commandes à droite.
    let bag = normal_bag_rect(main_rect, has_badge);
    vec![
        Rect::from_min_max(
            header.min,
            Pos2::new((bag.left() - 8.0).max(header.left()), header.bottom()),
        ),
        Rect::from_min_max(
            Pos2::new(bag.right() + 8.0, header.top()),
            Pos2::new(right, header.bottom()),
        ),
    ]
}

fn normal_status_rect(main_rect: Rect, badge_rect: Option<Rect>) -> Rect {
    if let Some(badge) = badge_rect {
        // L'alerte remplace seulement le badge, jamais le compteur à sa droite.
        return badge;
    }
    Rect::from_min_size(
        Pos2::new(main_rect.left() + 16.0, main_rect.top() + 130.0),
        Vec2::new((main_rect.width() - 32.0).max(0.0), 60.0),
    )
}

fn show_normal_counter(
    ui: &mut egui::Ui,
    main_rect: Rect,
    rounding: Rounding,
    view: MainView<'_>,
    actions: &mut InterfaceActions,
) {
    let badge_index = view.current_badge;
    let badge = badge_index.map(|index| &BADGES[index]);
    let has_badge = badge.is_some();
    let badge_rect = badge.map(|_| normal_badge_rect(main_rect));
    if let (Some(badge), Some(rect)) = (badge, badge_rect) {
        if view.status.is_none() {
            paint_badge_halo(
                ui,
                main_rect,
                rounding,
                rect,
                badge,
                view.now,
                view.badge_animation,
            );
        }
    }

    let header_height = normal_header_rect(main_rect, has_badge).height();
    let header_rect = normal_header_rect(main_rect, has_badge);
    ui.painter().line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(1.0_f32, alpha(HAIR, 0x22)),
    );
    paint_text(
        ui,
        Pos2::new(header_rect.left() + 16.0, header_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "iWD!",
        if has_badge { 20.0 } else { 23.0 },
        900,
        PINK,
        -0.06,
    );
    let gear_rect = normal_gear_rect(main_rect, has_badge);
    show_gear(
        ui,
        gear_rect,
        view.settings_animation,
        view.settings_open,
        view.options_locked,
        &mut actions.toggle_options,
    );
    let trophy_rect = normal_trophy_rect(main_rect, has_badge);
    if widget_view::show_absolute_control(
        ui,
        trophy_rect,
        PanelKind::Ranking,
        view.ranking_open,
        "Classement LAN",
    ) {
        actions.toggle_ranking = true;
    }
    if view.inventory_non_empty {
        let bag_rect = normal_bag_rect(main_rect, has_badge);
        if widget_view::show_absolute_control(
            ui,
            bag_rect,
            PanelKind::Inventory,
            view.inventory_open,
            "Inventaire des badges",
        ) {
            actions.toggle_inventory = true;
        }
    }
    let rank_rect = normal_rank_rect(main_rect, has_badge);
    let rank = view
        .rank
        .map_or_else(|| "-".into(), |(rank, count)| format!("{rank}/{count}"));
    paint_text(
        ui,
        rank_rect.center(),
        egui::Align2::CENTER_CENTER,
        &rank,
        10.0,
        700,
        HAIR,
        0.0,
    );

    let formatted = format_total(view.total);
    if let Some(rect) = badge_rect {
        // Le chiffre est centré verticalement sur la fenêtre, à droite du badge.
        // Le nom occupe une bande séparée tout en bas à droite.
        let counter_rect = normal_badge_counter_rect(main_rect, rect);
        if let Some(layout) =
            normal_badge_counter_text_layout(ui, main_rect, counter_rect, &formatted)
        {
            paint_fitted_total(ui, layout.total_rect, &formatted, layout.font_size);
            paint_text(
                ui,
                layout.clicks_center,
                egui::Align2::CENTER_CENTER,
                "CLICS",
                NORMAL_BADGE_CLICS_FONT_SIZE,
                900,
                MUTED,
                0.18,
            );
        }
    } else {
        let counter_rect = Rect::from_min_size(
            Pos2::new(main_rect.left(), main_rect.top() + header_height),
            Vec2::new(main_rect.width(), 86.0),
        );
        let font_size = fitted_font_size(ui, &formatted, (main_rect.width() - 50.0).max(0.0), 52.0);
        let total_rect = Rect::from_min_size(
            Pos2::new(counter_rect.left() + 25.0, counter_rect.top() + 4.0),
            Vec2::new((counter_rect.width() - 50.0).max(0.0), 56.0),
        );
        paint_fitted_total(ui, total_rect, &formatted, font_size);
        paint_text(
            ui,
            Pos2::new(counter_rect.center().x, counter_rect.bottom() - 13.0),
            egui::Align2::CENTER_CENTER,
            "CLICS",
            13.0,
            900,
            MUTED,
            0.18,
        );
    }

    if let Some(message) = view.status {
        let status_rect = normal_status_rect(main_rect, badge_rect);
        ui.painter().rect(
            status_rect,
            Rounding::same(12.0),
            INK,
            Stroke::new(1.0_f32, BORDER),
        );
        ui.painter().text(
            status_rect.center(),
            egui::Align2::CENTER_CENTER,
            shorten(message, if has_badge { 18 } else { 58 }),
            font(11.0, 400),
            ERROR,
        );
        ui.interact(status_rect, Id::new("v03_status"), Sense::hover())
            .on_hover_text(message);
        return;
    }

    if let (Some(index), Some(badge), Some(rect)) = (badge_index, badge, badge_rect) {
        paint_badge(
            ui,
            rect,
            view.badge_textures.get(index, false),
            view.badge_animation,
        );
        paint_badge_name(ui, main_rect, rect, badge, view.badge_animation);
    }
}

#[derive(Clone, Copy, Debug)]
struct NormalBadgeCounterTextLayout {
    font_size: f32,
    total_rect: Rect,
    clicks_center: Pos2,
}

fn normal_badge_counter_rect(main_rect: Rect, badge_rect: Rect) -> Rect {
    let left = badge_rect.right() + NORMAL_BADGE_NAME_GAP;
    let right = main_rect.right() - NORMAL_BADGE_MARGIN_X;
    let width = (right - left).max(0.0);
    let top = main_rect.top() + NORMAL_BADGE_HEADER_HEIGHT + NORMAL_BADGE_COUNTER_TOP_GAP;
    let bottom =
        normal_badge_name_rect(main_rect, badge_rect).top() - NORMAL_BADGE_COUNTER_NAME_GAP;
    let height = (bottom - top).max(0.0);
    if width <= 0.0 || height < NORMAL_BADGE_COUNTER_MIN_HEIGHT {
        return Rect::from_min_size(Pos2::new(left, top), Vec2::ZERO);
    }
    Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height))
}

fn normal_badge_counter_text_layout(
    ui: &egui::Ui,
    main_rect: Rect,
    counter_rect: Rect,
    formatted: &str,
) -> Option<NormalBadgeCounterTextLayout> {
    if counter_rect.width() <= 0.0 || counter_rect.height() <= 0.0 {
        return None;
    }
    let clicks_size = measure_text(ui, "CLICS", NORMAL_BADGE_CLICS_FONT_SIZE, 900, 0.18);
    let min_center_y = counter_rect.top() + NORMAL_BADGE_TOTAL_MIN_FONT_SIZE;
    let max_center_y = counter_rect.bottom()
        - NORMAL_BADGE_TOTAL_MIN_FONT_SIZE
        - NORMAL_BADGE_COUNTER_SECTION_GAP
        - clicks_size.y;
    if min_center_y > max_center_y {
        return None;
    }
    let center_y = main_rect.center().y.clamp(min_center_y, max_center_y);
    let space_above = center_y - counter_rect.top();
    let space_below =
        counter_rect.bottom() - center_y - NORMAL_BADGE_COUNTER_SECTION_GAP - clicks_size.y;
    let max_total_height = 2.0 * space_above.min(space_below);
    if max_total_height < NORMAL_BADGE_TOTAL_MIN_FONT_SIZE {
        return None;
    }
    let font_size =
        normal_badge_total_font_size(ui, formatted, counter_rect.width(), max_total_height);
    let total_size = measure_text(ui, formatted, font_size, 900, -0.045);
    let total_rect = egui::Align2::CENTER_CENTER
        .anchor_size(Pos2::new(counter_rect.center().x, center_y), total_size);
    let clicks_center = Pos2::new(
        counter_rect.center().x,
        total_rect.bottom() + NORMAL_BADGE_COUNTER_SECTION_GAP + clicks_size.y * 0.5,
    );
    Some(NormalBadgeCounterTextLayout {
        font_size,
        total_rect,
        clicks_center,
    })
}

fn normal_badge_name_rect(main_rect: Rect, badge_rect: Rect) -> Rect {
    let left = badge_rect.right() + NORMAL_BADGE_NAME_GAP;
    let width = (main_rect.right() - NORMAL_BADGE_MARGIN_X - left).max(0.0);
    let bottom = main_rect.bottom() - NORMAL_BADGE_MARGIN_BOTTOM;
    let height = NORMAL_BADGE_NAME_HEIGHT.min((bottom - main_rect.top()).max(0.0));
    Rect::from_min_size(Pos2::new(left, bottom - height), Vec2::new(width, height))
}

fn normal_badge_rect(main_rect: Rect) -> Rect {
    let available_height =
        (main_rect.height() - NORMAL_BADGE_TOP_OFFSET - NORMAL_BADGE_MARGIN_BOTTOM).max(0.0);
    let available_width = (main_rect.width() - 2.0 * NORMAL_BADGE_MARGIN_X).max(0.0);
    let size = NORMAL_BADGE_SIZE.min(available_height).min(available_width);
    Rect::from_min_size(
        Pos2::new(
            main_rect.left() + NORMAL_BADGE_MARGIN_X,
            main_rect.bottom() - NORMAL_BADGE_MARGIN_BOTTOM - size,
        ),
        Vec2::splat(size),
    )
}

fn settings_panel_selected(destination: Option<PanelKind>) -> bool {
    destination == Some(PanelKind::Settings)
}

fn show_gear(
    ui: &mut egui::Ui,
    rect: Rect,
    settings_animation: f32,
    settings_open: bool,
    options_locked: bool,
    toggle_options: &mut bool,
) {
    let sense = if options_locked {
        Sense::hover()
    } else {
        Sense::click()
    };
    let response = ui
        .interact(rect, Id::new("v03_options_gear"), sense)
        .on_hover_cursor(if options_locked {
            CursorIcon::Default
        } else {
            CursorIcon::PointingHand
        });
    *toggle_options |= response.clicked() && !options_locked;
    let open = settings_open;
    let fill = if open {
        alpha(PINK, 0x28)
    } else {
        alpha(Color32::from_rgb(34, 48, 77), 0xcc)
    };
    let foreground = if open { PINK_LIGHT } else { HAIR };
    let border = if open { PINK_LIGHT } else { alpha(HAIR, 0x55) };
    let angle = settings_animation * GEAR_OPEN_ANGLE_DEGREES * std::f32::consts::PI / 180.0;
    paint_solid_round_rect(
        ui,
        rect,
        Rounding::same(11.0),
        angle,
        fill,
        Stroke::new(1.0_f32, border),
    );
    paint_gear(ui.painter(), rect.center(), 10.0, foreground, angle);
    paint_focus(ui, rect, &response, Rounding::same(11.0));
}

#[allow(clippy::too_many_lines)]
fn show_settings_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    view: SettingsView,
    renderer: &Arc<Mutex<GlassRenderer>>,
    side: PanelSide,
) -> InterfaceActions {
    let mut actions = InterfaceActions::default();
    let rounding = side.panel(20.0);
    let border = if view.cover_open { RED_BRIGHT } else { PINK };

    // Ombres du panneau dans la viewport partagée. Les ombres natives externes
    // de la fenêtre sont traitées séparément par le backend système.
    paint_control_shadow(
        ui,
        panel_rect,
        rounding,
        alpha(Color32::BLACK, if view.cover_open { 0x66 } else { 0x55 }),
        if view.cover_open { 40.0 } else { 36.0 },
        Vec2::new(0.0, -14.0),
    );
    if view.cover_open {
        paint_control_shadow(ui, panel_rect, rounding, alpha(RED, 0x66), 42.0, Vec2::ZERO);
    } else {
        paint_control_shadow(
            ui,
            panel_rect,
            rounding,
            alpha(PINK, 0x18),
            24.0,
            Vec2::ZERO,
        );
    }

    // Le panneau CSS utilise overflow:hidden : son contenu et le couvercle sont
    // clippés ici, tandis que son ombre externe vient d'être peinte.
    ui.set_clip_rect(ui.clip_rect().intersect(panel_rect));
    let base_radial = view.cover_open.then_some(RadialGradient {
        center_x: 0.5,
        center_y: 0.9,
        radius: 0.58,
        color: alpha(RED, 0x44),
    });
    paint_gradient_rect(
        ui,
        panel_rect,
        rounding,
        155.0,
        &[
            GradientStop {
                at: 0.0,
                color: PANEL_LIGHT,
            },
            GradientStop {
                at: 1.0,
                color: NAVY,
            },
        ],
        base_radial,
        Stroke::new(1.0_f32, border),
    );

    if view.cover_open {
        let beacon_opacity = 0.35 + view.pulse * 0.55;
        paint_gradient_rect(
            ui,
            panel_rect.shrink(1.0),
            side.panel(18.0),
            0.0,
            &[
                GradientStop {
                    at: 0.0,
                    color: Color32::TRANSPARENT,
                },
                GradientStop {
                    at: 1.0,
                    color: Color32::TRANSPARENT,
                },
            ],
            Some(RadialGradient {
                center_x: 0.5,
                center_y: 0.88,
                radius: 0.62,
                color: alpha(RED_BRIGHT, 0x38).gamma_multiply(beacon_opacity),
            }),
            Stroke::NONE,
        );
        paint_inner_shadow(ui, panel_rect, rounding, alpha(RED, 0x2e), 34.0, Vec2::ZERO);
    }

    let header_rect = Rect::from_min_size(
        panel_rect.min + Vec2::new(1.0, 1.0),
        Vec2::new(panel_rect.width() - 2.0, 44.0),
    );
    ui.painter().line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(1.0_f32, alpha(HAIR, 0x22)),
    );
    paint_text(
        ui,
        Pos2::new(header_rect.left() + 18.0, header_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Paramètres",
        17.0,
        850,
        WHITE,
        0.0,
    );
    let close_rect = Rect::from_center_size(
        Pos2::new(header_rect.right() - 14.0 - 16.0, header_rect.center().y),
        Vec2::splat(32.0),
    );
    let close_sense = if view.close_locked() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let close_response = ui
        .interact(close_rect, Id::new("v03_close_settings"), close_sense)
        .on_hover_cursor(if view.close_locked() {
            CursorIcon::Default
        } else {
            CursorIcon::PointingHand
        });
    actions.close_options = close_response.clicked() && !view.close_locked();
    paint_close_icon(ui, close_rect, MUTED);
    paint_focus(ui, close_rect, &close_response, Rounding::same(8.0));

    let diagnostic_rect = Rect::from_center_size(
        Pos2::new(close_rect.left() - 8.0 - 39.0, header_rect.center().y),
        Vec2::new(78.0, 28.0),
    );
    let diagnostic_sense = if view.interaction_locked() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let diagnostic_response = ui
        .interact(
            diagnostic_rect,
            Id::new("v05_open_diagnostic"),
            diagnostic_sense,
        )
        .on_hover_text("Capture et réseau local");
    if diagnostic_response.clicked() && !view.interaction_locked() {
        actions.open_diagnostic = true;
    }
    paint_solid_round_rect(
        ui,
        diagnostic_rect,
        Rounding::same(8.0),
        0.0,
        alpha(Color32::from_rgb(34, 48, 77), 0xcc),
        Stroke::new(1.0_f32, alpha(HAIR, 0x55)),
    );
    paint_text(
        ui,
        diagnostic_rect.center(),
        egui::Align2::CENTER_CENTER,
        "Diagnostic",
        10.0,
        750,
        HAIR,
        0.0,
    );
    paint_focus(
        ui,
        diagnostic_rect,
        &diagnostic_response,
        Rounding::same(8.0),
    );

    let drag_rect = Rect::from_min_max(
        header_rect.min,
        Pos2::new(diagnostic_rect.left() - 8.0, header_rect.bottom()),
    );
    let drag_sense = if view.native_wayland || view.interaction_locked() {
        Sense::hover()
    } else {
        Sense::drag()
    };
    let drag_response = ui.interact(drag_rect, Id::new("v03_settings_drag"), drag_sense);
    if drag_response.hovered() && !view.native_wayland && !view.interaction_locked() {
        ui.ctx()
            .output_mut(|output| output.cursor_icon = CursorIcon::Grab);
    }
    actions.start_drag =
        drag_response.drag_started() && !view.native_wayland && !view.interaction_locked();

    let body_x = panel_rect.left() + 19.0;
    let body_width = panel_rect.width() - 38.0;
    let always_rect = Rect::from_min_size(
        Pos2::new(body_x, header_rect.bottom() + 59.0),
        Vec2::new(body_width, 34.0),
    );
    paint_text(
        ui,
        Pos2::new(always_rect.left(), always_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Toujours au-dessus",
        15.0,
        750,
        TEXT,
        0.0,
    );
    let toggle_rect = Rect::from_center_size(
        Pos2::new(always_rect.right() - 24.0, always_rect.center().y),
        Vec2::new(48.0, 28.0),
    );
    let toggle_sense = if view.interaction_locked() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let toggle_response = ui
        .interact(
            toggle_rect,
            Id::new("v03_always_on_top_switch"),
            toggle_sense,
        )
        .on_hover_cursor(if view.interaction_locked() {
            CursorIcon::Default
        } else {
            CursorIcon::PointingHand
        });
    if toggle_response.clicked() && !view.interaction_locked() {
        actions.always_on_top = Some(!view.always_on_top);
    }
    paint_toggle(ui, toggle_rect, view.toggle_animation);
    paint_focus(ui, toggle_rect, &toggle_response, Rounding::same(14.0));

    let mode_label_y = always_rect.bottom() + 5.0;
    let mode_label_height = measure_text(ui, "Mode d’affichage", 12.0, 750, 0.0).y;
    paint_text(
        ui,
        Pos2::new(body_x, mode_label_y),
        egui::Align2::LEFT_TOP,
        "Mode d’affichage",
        12.0,
        750,
        MUTED,
        0.0,
    );
    let mode_rect = Rect::from_min_size(
        Pos2::new(body_x, mode_label_y + mode_label_height + 7.0),
        Vec2::new(body_width, 42.0),
    );
    show_mode_switch(ui, mode_rect, view, &mut actions);

    let tier_sounds_rect = Rect::from_min_size(
        Pos2::new(body_x, mode_rect.bottom() + 5.0),
        Vec2::new(body_width, 42.0),
    );
    let tier_toggle_rect = Rect::from_center_size(
        Pos2::new(tier_sounds_rect.left() + 24.0, tier_sounds_rect.center().y),
        Vec2::new(48.0, 28.0),
    );
    let tier_toggle_sense = if view.interaction_locked() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let tier_toggle_response = ui
        .interact(
            tier_toggle_rect,
            Id::new("v03_tier_sounds_switch"),
            tier_toggle_sense,
        )
        .on_hover_cursor(if view.interaction_locked() {
            CursorIcon::Default
        } else {
            CursorIcon::PointingHand
        });
    if tier_toggle_response.clicked() && !view.interaction_locked() {
        actions.tier_sounds = Some(!view.tier_sounds);
    }
    paint_toggle(ui, tier_toggle_rect, view.tier_sounds_animation);
    paint_focus(
        ui,
        tier_toggle_rect,
        &tier_toggle_response,
        Rounding::same(14.0),
    );
    let tier_label = "Activer les sons de passage de palier";
    let tier_text_x = tier_toggle_rect.right() + 12.0;
    let tier_text_width = (tier_sounds_rect.right() - tier_text_x).max(0.0);
    let tier_font_size = fit_font_size_with_min(tier_text_width, 15.0, 10.0, |size| {
        measure_text(ui, tier_label, size, 750, 0.0).x
    });
    paint_text(
        ui,
        Pos2::new(tier_text_x, tier_sounds_rect.center().y),
        egui::Align2::LEFT_CENTER,
        tier_label,
        tier_font_size,
        750,
        TEXT,
        0.0,
    );

    let separator_y = tier_sounds_rect.bottom() + 6.0;
    ui.painter().line_segment(
        [
            Pos2::new(body_x, separator_y),
            Pos2::new(body_x + body_width, separator_y),
        ],
        Stroke::new(1.0_f32, alpha(HAIR, 0x22)),
    );
    let reset_title_y = separator_y + 6.0;
    let reset_title_height = measure_text(ui, "Reset sécurisé", 15.0, 850, 0.0).y;
    paint_text(
        ui,
        Pos2::new(body_x, reset_title_y),
        egui::Align2::LEFT_TOP,
        "Reset sécurisé",
        15.0,
        850,
        TEXT,
        0.0,
    );
    let description_y = reset_title_y + reset_title_height + 4.0;
    let description = if view.confirming {
        "Les autres commandes annulent la confirmation."
    } else {
        "Ouvre la protection avant d’accéder au bouton."
    };
    let mut description_job = text_job(description, 12.0, 400, MUTED, 0.0);
    description_job.sections[0].format.line_height = Some(12.0 * 1.4);
    let description_galley = ui.painter().layout_job(description_job);
    ui.painter().galley(
        Pos2::new(body_x, description_y),
        description_galley.clone(),
        MUTED,
    );
    let stage_y = description_y + description_galley.size().y + 12.0 + 46.0;

    show_reset_assembly(
        ui,
        body_x,
        body_width,
        stage_y,
        panel_rect.top() + SETTINGS_CONFIRM_SIZE.y - RESET_TRAY_HEIGHT,
        view,
        renderer,
        &mut actions,
    );
    actions
}

// None indique que le premier inventaire evdev est encore en cours.
fn startup_capture_prompt(status: Option<&CaptureStatus>) -> Option<bool> {
    match status {
        None => Some(false),
        Some(status) if status.scanning => None,
        Some(status) => Some(!status.active),
    }
}

fn show_pseudo_row(
    ui: &mut egui::Ui,
    panel: Rect,
    value: &mut String,
    error: Option<&str>,
    notice: Option<&str>,
    locked: bool,
) -> bool {
    let row = Rect::from_min_size(panel.min + Vec2::new(19.0, 53.0), Vec2::new(322.0, 28.0));
    let mut save = false;
    ui.allocate_ui_at_rect(row, |ui| {
        ui.set_enabled(!locked);
        ui.horizontal_centered(|ui| {
            ui.label(egui::RichText::new("Pseudo").color(TEXT));
            let field = ui.add(
                egui::TextEdit::singleline(value)
                    .id_source("settings_pseudo")
                    .desired_width(155.0)
                    .hint_text("Votre pseudo"),
            );
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            save = ui.button("Appliquer").clicked() || enter;
        });
    });
    if let Some(message) = error.or(notice) {
        let color = if error.is_some() { ERROR } else { HAIR };
        let status = Rect::from_min_size(row.left_bottom(), Vec2::new(row.width(), 19.0));
        let label = egui::RichText::new(shorten(message, 47))
            .size(11.0)
            .color(color);
        ui.put(status, egui::Label::new(label).wrap(false))
            .on_hover_text(message);
    }
    save && !locked
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TotalEditLayout {
    label_y: f32,
    input: Rect,
    apply: Rect,
    message: Rect,
}

fn total_edit_layout(panel_rect: Rect) -> TotalEditLayout {
    let body_x = panel_rect.left() + 19.0;
    let body_width = panel_rect.width() - 38.0;
    let message = Rect::from_min_size(
        Pos2::new(body_x, panel_rect.bottom() - 24.0),
        Vec2::new(body_width, 16.0),
    );
    let row_y = message.top() - 6.0 - 34.0;
    let gap = 8.0;
    let apply_width = OPEN_HERE_SIZE.x;
    let input = Rect::from_min_size(
        Pos2::new(body_x, row_y),
        Vec2::new((body_width - gap - apply_width).max(0.0), 34.0),
    );
    let apply = Rect::from_min_size(
        Pos2::new(input.right() + gap, row_y),
        Vec2::new(apply_width, 34.0),
    );
    TotalEditLayout {
        label_y: row_y - 19.0,
        input,
        apply,
        message,
    }
}

fn show_total_edit_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    view: TotalEditView<'_>,
) -> InterfaceActions {
    let TotalEditView {
        value,
        error,
        notice,
        in_flight,
    } = view;
    let mut actions = InterfaceActions::default();
    let layout = total_edit_layout(panel_rect);
    ui.set_clip_rect(ui.clip_rect().intersect(panel_rect));
    paint_text(
        ui,
        Pos2::new(layout.input.left(), layout.label_y),
        egui::Align2::LEFT_TOP,
        "Mode test : total de clics, dossier jetable",
        11.0,
        750,
        MUTED,
        0.0,
    );

    let input_border = if error.is_some() { RED_BRIGHT } else { BLUE };
    ui.painter().rect(
        layout.input,
        Rounding::same(9.0),
        alpha(INK, 0xcc),
        Stroke::new(1.0_f32, input_border),
    );
    let input_inner = layout.input.shrink2(Vec2::new(10.0, 2.0));
    let input_response = ui
        .add_enabled_ui(!in_flight, |ui| {
            ui.put(
                input_inner,
                egui::TextEdit::singleline(value)
                    .id(Id::new("v03_total_edit_input"))
                    .font(font(14.0, 750))
                    .text_color(WHITE)
                    .horizontal_align(egui::Align::Center)
                    .frame(false)
                    .hint_text("0")
                    .desired_width(input_inner.width()),
            )
        })
        .inner;
    if !in_flight
        && input_response.has_focus()
        && ui.input(|input| input.key_pressed(egui::Key::Enter))
    {
        actions.apply_total = true;
    }
    paint_focus(ui, layout.input, &input_response, Rounding::same(9.0));

    let apply_sense = if in_flight {
        Sense::hover()
    } else {
        Sense::click()
    };
    let apply_response = ui
        .interact(layout.apply, Id::new("v03_apply_total"), apply_sense)
        .on_hover_cursor(if in_flight {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::PointingHand
        });
    actions.apply_total |= apply_response.clicked() && !in_flight;
    let (fill, border, text) = if in_flight {
        (TOGGLE_OFF, BORDER, MUTED)
    } else {
        (alpha(BLUE, 0x38), BLUE, WHITE)
    };
    paint_action_button(
        ui,
        layout.apply,
        if in_flight { "…" } else { "Appliquer" },
        fill,
        border,
        text,
        800,
    );
    paint_focus(ui, layout.apply, &apply_response, Rounding::same(10.0));

    let (message, color) = if let Some(error) = error {
        (error, ERROR)
    } else if let Some(notice) = notice {
        (notice, BLUE)
    } else if in_flight {
        ("Sauvegarde dans le dossier de test…", MUTED)
    } else {
        ("Chiffres uniquement ; Entrée pour appliquer.", MUTED)
    };
    paint_text(
        ui,
        layout.message.min,
        egui::Align2::LEFT_TOP,
        &shorten(message, 52),
        11.0,
        400,
        color,
        0.0,
    );
    ui.interact(
        layout.message,
        Id::new("v03_total_edit_message"),
        Sense::hover(),
    )
    .on_hover_text(message);
    actions
}

fn show_mode_switch(
    ui: &mut egui::Ui,
    rect: Rect,
    view: SettingsView,
    actions: &mut InterfaceActions,
) {
    ui.painter().rect(
        rect,
        Rounding::same(12.0),
        alpha(INK, 0x88),
        Stroke::new(1.0_f32, alpha(HAIR, 0x2e)),
    );
    let inner = rect.shrink2(Vec2::splat(5.0));
    let gap = 4.0;
    let button_width = (inner.width() - gap) * 0.5;
    for (index, mode) in [DisplayMode::Compact, DisplayMode::Normal]
        .into_iter()
        .enumerate()
    {
        let button_rect = Rect::from_min_size(
            Pos2::new(
                inner.left() + index as f32 * (button_width + gap),
                inner.top(),
            ),
            Vec2::new(button_width, inner.height()),
        );
        let sense = if view.interaction_locked() {
            Sense::hover()
        } else {
            Sense::click()
        };
        let response = ui
            .interact(button_rect, Id::new(("v03_mode", index)), sense)
            .on_hover_cursor(if view.interaction_locked() {
                CursorIcon::Default
            } else {
                CursorIcon::PointingHand
            });
        if response.clicked() && !view.interaction_locked() {
            actions.mode = Some(mode);
        }
        let active = view.mode == mode;
        if active {
            ui.painter().rect(
                button_rect,
                Rounding::same(8.0),
                alpha(BLUE, 0x24),
                Stroke::new(1.0_f32, BLUE),
            );
        }
        paint_text(
            ui,
            button_rect.center(),
            egui::Align2::CENTER_CENTER,
            if mode == DisplayMode::Compact {
                "Compact"
            } else {
                "Normal"
            },
            14.0,
            if active { 800 } else { 650 },
            if active { WHITE } else { MUTED },
            0.0,
        );
        paint_focus(ui, button_rect, &response, Rounding::same(8.0));
    }
}

#[allow(clippy::too_many_arguments)]
fn show_reset_assembly(
    ui: &mut egui::Ui,
    body_x: f32,
    body_width: f32,
    stage_y: f32,
    tray_top: f32,
    view: SettingsView,
    renderer: &Arc<Mutex<GlassRenderer>>,
    actions: &mut InterfaceActions,
) {
    let stage_rect = Rect::from_min_size(Pos2::new(body_x, stage_y), Vec2::new(body_width, 74.0));
    let cover_rect = stage_rect.expand(10.0);
    let reset_enabled = view.cover_open && !view.confirming && !view.interaction_locked();
    let reset_sense = if reset_enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let reset_response = ui
        .interact(stage_rect, Id::new("v03_reset_button"), reset_sense)
        .on_hover_cursor(if reset_enabled {
            CursorIcon::PointingHand
        } else {
            CursorIcon::NotAllowed
        });
    if reset_response.clicked() && reset_enabled {
        actions.request_reset = true;
    }

    let disabled_opacity = if view.cover_open { 1.0 } else { 0.72 };
    let pulse = view.pulse.clamp(0.0, 1.0);
    if view.cover_open {
        paint_control_shadow(
            ui,
            stage_rect,
            Rounding::same(13.0),
            mix_css(alpha(RED, 0x88), alpha(RED_BRIGHT, 0xcc), pulse),
            lerp(20.0, 42.0, pulse),
            Vec2::ZERO,
        );
    }
    let reset_stops = if view.cover_open {
        [
            GradientStop {
                at: 0.0,
                color: RED_BRIGHT,
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(169, 31, 50),
            },
        ]
    } else {
        [
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(104, 28, 42),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(63, 20, 32),
            },
        ]
    };
    paint_gradient_rect(
        ui,
        stage_rect,
        Rounding::same(13.0),
        180.0,
        &reset_stops.map(|stop| GradientStop {
            at: stop.at,
            color: stop.color.gamma_multiply(disabled_opacity),
        }),
        None,
        Stroke::new(
            2.0_f32,
            if view.cover_open {
                PINK_LIGHT
            } else {
                Color32::from_rgb(127, 29, 45)
            }
            .gamma_multiply(disabled_opacity),
        ),
    );
    paint_inner_shadow(
        ui,
        stage_rect,
        Rounding::same(13.0),
        if view.cover_open {
            alpha(WHITE, lerp(85.0, 136.0, pulse) as u8)
        } else {
            alpha(Color32::BLACK, 0x66)
        },
        if view.cover_open { 1.0 } else { 12.0 },
        if view.cover_open {
            Vec2::new(0.0, 1.0)
        } else {
            Vec2::new(0.0, 4.0)
        },
    );

    let foreground = if view.cover_open {
        WHITE
    } else {
        Color32::from_rgb(232, 163, 173)
    }
    .gamma_multiply(disabled_opacity);
    let label = "RESET";
    let label_width = measure_text(ui, label, 20.0, 900, 0.08).x;
    let group_width = 24.0 + 10.0 + label_width;
    let group_x = stage_rect.center().x - group_width * 0.5;
    paint_power_icon(
        ui.painter(),
        Pos2::new(group_x + 12.0, stage_rect.center().y),
        11.0,
        foreground,
    );
    paint_text(
        ui,
        Pos2::new(group_x + 34.0, stage_rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        20.0,
        900,
        foreground,
        0.08,
    );
    paint_focus(ui, stage_rect, &reset_response, Rounding::same(13.0));

    // La rotation peut sortir largement du rectangle fermé : le callback couvre
    // toute la viewport pour ne pas couper le couvercle pendant son ouverture.
    let callback_rect = ui.max_rect();
    let callback_renderer = Arc::clone(renderer);
    let callback = egui_glow::CallbackFn::new(move |info, painter| {
        rendering::lock_renderer(&callback_renderer).paint_cover(
            painter.gl(),
            &info,
            cover_rect,
            view.cover_angle.to_radians(),
        );
    });
    ui.painter().add(egui::PaintCallback {
        rect: callback_rect,
        callback: Arc::new(callback),
    });

    paint_hinge(ui, stage_rect, true);
    paint_hinge(ui, stage_rect, false);

    let stem_rect = Rect::from_min_size(
        Pos2::new(stage_rect.center().x - 1.5, stage_rect.bottom() + 17.0),
        Vec2::new(3.0, 15.0),
    );
    paint_gradient_rect(
        ui,
        stem_rect,
        Rounding::same(0.0),
        180.0,
        &[
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(203, 213, 225),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(100, 116, 139),
            },
        ],
        None,
        Stroke::NONE,
    );
    let button_rect = Rect::from_min_size(
        Pos2::new(
            stage_rect.center().x - OPEN_HERE_SIZE.x * 0.5,
            stem_rect.bottom(),
        ),
        OPEN_HERE_SIZE,
    );
    // Le tiroir, y compris pendant son animation, ne doit pas recouvrir ce bouton.
    debug_assert!(button_rect.bottom() <= tray_top);
    let button_sense = if view.cover_locked() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let button_response = ui
        .interact(button_rect, Id::new("v03_open_here"), button_sense)
        .on_hover_cursor(if view.cover_locked() {
            CursorIcon::Default
        } else {
            CursorIcon::PointingHand
        });
    if button_response.clicked() && !view.cover_locked() {
        if view.confirming {
            actions.cancel_reset = true;
        } else {
            actions.toggle_cover = true;
        }
    }
    let button_opacity = if view.cover_locked() { 0.72 } else { 1.0 };
    let button_rect_painted =
        button_rect.translate(Vec2::new(0.0, if view.cover_open { 3.0 } else { 0.0 }));
    paint_control_shadow(
        ui,
        button_rect_painted,
        Rounding::same(8.0),
        alpha(Color32::BLACK, 0x66),
        10.0,
        Vec2::new(0.0, 6.0),
    );
    ui.painter().rect(
        Rect::from_min_size(
            button_rect_painted.min + Vec2::new(0.0, 4.0),
            button_rect_painted.size(),
        ),
        Rounding::same(8.0),
        Color32::from_rgb(71, 85, 105).gamma_multiply(button_opacity),
        Stroke::NONE,
    );
    let button_stops = if view.cover_open {
        [
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(100, 116, 139),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(51, 65, 85),
            },
        ]
    } else {
        [
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(226, 232, 240),
            },
            GradientStop {
                at: 1.0,
                color: METAL,
            },
        ]
    };
    paint_gradient_rect(
        ui,
        button_rect_painted,
        Rounding::same(8.0),
        180.0,
        &button_stops.map(|stop| GradientStop {
            at: stop.at,
            color: stop.color.gamma_multiply(button_opacity),
        }),
        None,
        Stroke::new(1.0_f32, alpha(WHITE, 0x88).gamma_multiply(button_opacity)),
    );
    paint_inner_shadow(
        ui,
        button_rect_painted,
        Rounding::same(8.0),
        alpha(WHITE, 0xaa),
        1.0,
        Vec2::new(0.0, 1.0),
    );
    paint_text(
        ui,
        button_rect_painted.center(),
        egui::Align2::CENTER_CENTER,
        "open here",
        12.0,
        850,
        if view.cover_open {
            WHITE
        } else {
            Color32::from_rgb(15, 23, 42)
        }
        .gamma_multiply(button_opacity),
        0.02,
    );
    paint_focus(
        ui,
        button_rect_painted,
        &button_response,
        Rounding::same(8.0),
    );
}

fn paint_action_button(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    fill: Color32,
    border: Color32,
    text: Color32,
    weight: u16,
) {
    ui.painter().rect(
        rect,
        Rounding::same(10.0),
        fill,
        Stroke::new(1.0_f32, border),
    );
    paint_text(
        ui,
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        14.0,
        weight,
        text,
        0.0,
    );
}

fn paint_focus(ui: &mut egui::Ui, rect: Rect, response: &egui::Response, rounding: Rounding) {
    if response.has_focus() {
        let radius = rounding
            .nw
            .max(rounding.ne)
            .max(rounding.sw)
            .max(rounding.se);
        ui.painter().rect(
            rect.expand(3.0),
            Rounding::same(radius + 3.0),
            Color32::TRANSPARENT,
            Stroke::new(2.0_f32, PINK_LIGHT),
        );
    }
}

fn paint_close_icon(ui: &mut egui::Ui, rect: Rect, color: Color32) {
    let inset = 7.0;
    ui.painter().line_segment(
        [rect.min + Vec2::splat(inset), rect.max - Vec2::splat(inset)],
        Stroke::new(1.8_f32, color),
    );
    ui.painter().line_segment(
        [
            Pos2::new(rect.right() - inset, rect.top() + inset),
            Pos2::new(rect.left() + inset, rect.bottom() - inset),
        ],
        Stroke::new(1.8_f32, color),
    );
}

fn paint_toggle(ui: &mut egui::Ui, rect: Rect, animation: f32) {
    let animation = animation.clamp(0.0, 1.0);
    ui.painter().rect(
        rect,
        Rounding::same(14.0),
        mix_css(TOGGLE_OFF, alpha(BLUE, 0x32), animation),
        Stroke::new(1.0_f32, mix_css(BORDER, BLUE, animation)),
    );
    let radius = 10.0;
    let left_x = rect.left() + 4.0 + radius;
    let center = Pos2::new(left_x + 20.0 * animation, rect.center().y);
    let knob_rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    paint_control_shadow(
        ui,
        knob_rect,
        Rounding::same(radius),
        alpha(Color32::BLACK, 0x55),
        5.0,
        Vec2::new(0.0, 2.0),
    );
    ui.painter()
        .circle_filled(center, radius, mix_css(MUTED, BLUE, animation));
}

fn paint_hinge(ui: &mut egui::Ui, stage_rect: Rect, left: bool) {
    let x = if left {
        stage_rect.left() + 20.0
    } else {
        stage_rect.right() - 62.0
    };
    let rect = Rect::from_min_size(Pos2::new(x, stage_rect.top() - 25.0), Vec2::new(42.0, 29.0));
    paint_control_shadow(
        ui,
        rect,
        Rounding::same(7.0),
        alpha(Color32::BLACK, 0x88),
        4.0,
        Vec2::new(0.0, 4.0),
    );
    let top = Rect::from_min_size(rect.min + Vec2::new(5.0, 0.0), Vec2::new(32.0, 10.0));
    let bottom = Rect::from_min_size(
        Pos2::new(rect.left(), rect.bottom() - 17.0),
        Vec2::new(42.0, 17.0),
    );
    paint_gradient_rect(
        ui,
        top,
        Rounding::same(4.0),
        180.0,
        &[
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(203, 213, 225),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(100, 116, 139),
            },
        ],
        None,
        Stroke::new(1.0_f32, alpha(Color32::from_rgb(203, 213, 225), 0x55)),
    );
    paint_gradient_rect(
        ui,
        bottom,
        Rounding::same(7.0),
        90.0,
        &[
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(71, 85, 105),
            },
            GradientStop {
                at: 0.45,
                color: Color32::from_rgb(203, 213, 225),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(100, 116, 139),
            },
        ],
        None,
        Stroke::new(1.0_f32, alpha(Color32::from_rgb(226, 232, 240), 0x66)),
    );
    for offset in HINGE_SCREW_OFFSETS {
        let center = Pos2::new(rect.left() + offset, bottom.top() + HINGE_SCREW_CENTER_Y);
        ui.painter()
            .circle_filled(center, 2.5, Color32::from_rgb(30, 41, 59));
        ui.painter().circle_stroke(
            center + Vec2::new(0.0, 0.6),
            1.8,
            Stroke::new(0.8_f32, alpha(Color32::BLACK, 0xaa)),
        );
    }
}

fn paint_gear(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, angle: f32) {
    // Huit dents courtes autour d'une couronne épaisse : sans rayons ni double
    // moyeu, la silhouette reste une roue dentée plutôt qu'un gouvernail.
    painter.circle_stroke(center, radius * 0.58, Stroke::new(radius * 0.34, color));
    for index in 0..GEAR_TEETH {
        let tooth_angle = angle + index as f32 * std::f32::consts::TAU / GEAR_TEETH as f32;
        painter.add(egui::Shape::convex_polygon(
            gear_tooth_points(center, radius, tooth_angle).to_vec(),
            color,
            Stroke::NONE,
        ));
    }
}

fn gear_tooth_points(center: Pos2, radius: f32, angle: f32) -> [Pos2; 4] {
    [
        polar(center, radius * 0.70, angle - GEAR_TOOTH_HALF_ANGLE),
        polar(center, radius, angle - GEAR_TOOTH_HALF_ANGLE * 0.60),
        polar(center, radius, angle + GEAR_TOOTH_HALF_ANGLE * 0.60),
        polar(center, radius * 0.70, angle + GEAR_TOOTH_HALF_ANGLE),
    ]
}

fn paint_power_icon(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    // Symbole Power original, tracé par arcs et segments plutôt qu'un glyphe.
    let points: Vec<Pos2> = (0..=48)
        .map(|step| {
            let angle = (-60.0 + 300.0 * step as f32 / 48.0).to_radians();
            polar(center, radius * 0.82, angle)
        })
        .collect();
    painter.add(egui::Shape::Path(egui::epaint::PathShape {
        points,
        closed: false,
        fill: Color32::TRANSPARENT,
        stroke: Stroke::new(2.0_f32, color),
    }));
    painter.line_segment(
        [
            center + Vec2::new(0.0, -radius),
            center + Vec2::new(0.0, -radius * 0.05),
        ],
        Stroke::new(2.2_f32, color),
    );
}

fn polar(center: Pos2, radius: f32, angle: f32) -> Pos2 {
    center + Vec2::new(radius * angle.cos(), radius * angle.sin())
}

fn text_job(
    text: &str,
    size: f32,
    weight: u16,
    color: Color32,
    letter_spacing_em: f32,
) -> egui::text::LayoutJob {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), font(size, weight), color);
    job.sections[0].format.extra_letter_spacing = size * letter_spacing_em;
    job
}

fn measure_text(ui: &egui::Ui, text: &str, size: f32, weight: u16, letter_spacing_em: f32) -> Vec2 {
    ui.painter()
        .layout_job(text_job(
            text,
            size,
            weight,
            Color32::WHITE,
            letter_spacing_em,
        ))
        .size()
}

#[allow(clippy::too_many_arguments)]
fn paint_text(
    ui: &mut egui::Ui,
    pos: Pos2,
    anchor: egui::Align2,
    text: &str,
    size: f32,
    weight: u16,
    color: Color32,
    letter_spacing_em: f32,
) -> Rect {
    let galley = ui
        .painter()
        .layout_job(text_job(text, size, weight, color, letter_spacing_em));
    let rect = anchor.anchor_size(pos, galley.size());
    ui.painter().galley(rect.min, galley, color);
    rect
}

fn paint_fitted_total(ui: &mut egui::Ui, rect: Rect, formatted: &str, font_size: f32) {
    paint_text(
        ui,
        rect.center(),
        egui::Align2::CENTER_CENTER,
        formatted,
        font_size,
        900,
        WHITE,
        -0.045,
    );
}

fn main_rect_at(origin: Pos2, layout: Layout) -> Rect {
    Rect::from_min_size(origin + layout.main_offset, layout.main_size)
}

fn panel_rect_at(origin: Pos2, layout: Layout, options_animation: f32) -> Rect {
    Rect::from_min_size(
        origin + layout.panel_offset + Vec2::new(0.0, 12.0 * (1.0 - options_animation)),
        layout.panel_size,
    )
}

fn initial_viewport_origin(monitor_size: Vec2, layout: Layout) -> Pos2 {
    Pos2::new(
        (monitor_size.x - SCREEN_MARGIN - layout.main_offset.x - layout.main_size.x).max(0.0),
        (monitor_size.y - SCREEN_MARGIN - layout.main_offset.y - layout.main_size.y).max(0.0),
    )
}

fn viewport_origin(anchor: MainAnchor, layout: Layout) -> Pos2 {
    Pos2::new(
        anchor.center_x - layout.main_offset.x - layout.main_size.x * 0.5,
        anchor.bottom_y - layout.main_offset.y - layout.main_size.y,
    )
}

fn viewport_command_timed_out(started_at: Option<f64>, now: f64) -> bool {
    started_at.is_some_and(|started| now - started >= VIEWPORT_COMMAND_TIMEOUT_SECONDS)
}

#[cfg(test)]
fn transition_origin(target_origin: Pos2, actual_origin: Pos2) -> Pos2 {
    Pos2::new(
        target_origin.x - actual_origin.x,
        target_origin.y - actual_origin.y,
    )
}

fn viewport_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.input(|input| input.viewport().outer_rect.or(input.viewport().inner_rect))
}

fn window_level(always_on_top: bool) -> WindowLevel {
    if always_on_top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }
}

fn sanitize_confirmation_value(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_ascii_digit())
        .take(RESET_MAX_DIGITS)
        .collect()
}

fn confirmation_matches(value: &str, total: u64) -> bool {
    !value.is_empty() && value.parse::<u64>() == Ok(total)
}

fn parse_total_edit(value: &str) -> Result<u64, &'static str> {
    if value.is_empty() {
        return Err("Saisis un total avant d’appliquer.");
    }
    if !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("Chiffres ASCII uniquement, sans espace ni signe.");
    }
    value
        .parse::<u64>()
        .map_err(|_| "Total trop grand ; maximum : 18446744073709551615.")
}

fn normal_badge_total_font_size(ui: &egui::Ui, text: &str, max_width: f32, max_height: f32) -> f32 {
    let fits = |size| {
        let measured = measure_text(ui, text, size, 900, -0.045);
        measured.x <= max_width && measured.y <= max_height
    };
    if fits(NORMAL_BADGE_TOTAL_MAX_FONT_SIZE) {
        return NORMAL_BADGE_TOTAL_MAX_FONT_SIZE;
    }
    if !fits(NORMAL_BADGE_TOTAL_MIN_FONT_SIZE) {
        return NORMAL_BADGE_TOTAL_MIN_FONT_SIZE;
    }

    // Dix itérations suffisent pour ajuster la police sans multiplier les mesures
    // de texte à chaque image, y compris pendant les animations des halos.
    let mut low = NORMAL_BADGE_TOTAL_MIN_FONT_SIZE;
    let mut high = NORMAL_BADGE_TOTAL_MAX_FONT_SIZE;
    for _ in 0..10 {
        let middle = (low + high) * 0.5;
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

fn fitted_font_size(ui: &egui::Ui, text: &str, max_width: f32, preferred_size: f32) -> f32 {
    fit_font_size_with_min(max_width, preferred_size, 6.0, |size| {
        measure_text(ui, text, size, 900, -0.045).x
    })
}

#[cfg(test)]
fn fit_font_size(max_width: f32, preferred_size: f32, width_at_size: impl Fn(f32) -> f32) -> f32 {
    fit_font_size_with_min(max_width, preferred_size, 12.0, width_at_size)
}

fn fit_font_size_with_min(
    max_width: f32,
    preferred_size: f32,
    minimum_size: f32,
    width_at_size: impl Fn(f32) -> f32,
) -> f32 {
    let mut size = preferred_size;
    while size > minimum_size && width_at_size(size) > max_width {
        size = (size - 1.0).max(minimum_size);
    }
    size
}

fn format_total(total: u64) -> String {
    let digits = total.to_string();
    let mut formatted = String::new();
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            formatted.push('\u{202f}');
        }
        formatted.push(character);
    }
    formatted
}

fn shorten(text: &str, maximum: usize) -> String {
    let mut chars = text.chars();
    let shortened: String = chars.by_ref().take(maximum).collect();
    if chars.next().is_some() {
        format!("{shortened}…")
    } else {
        shortened
    }
}

fn lerp(first: f32, second: f32, value: f32) -> f32 {
    first + (second - first) * value
}

fn alpha(color: Color32, alpha: u8) -> Color32 {
    let straight = straight_rgba(color);
    color_from_straight([straight[0], straight[1], straight[2], alpha as f32 / 255.0])
}

#[derive(Clone, Copy)]
struct GradientStop {
    at: f32,
    color: Color32,
}

#[derive(Clone, Copy)]
struct RadialGradient {
    center_x: f32,
    center_y: f32,
    radius: f32,
    color: Color32,
}

fn premultiplied_rgba(color: Color32) -> [f32; 4] {
    let channels = color.to_array();
    [
        channels[0] as f32 / 255.0,
        channels[1] as f32 / 255.0,
        channels[2] as f32 / 255.0,
        channels[3] as f32 / 255.0,
    ]
}

fn straight_rgba(color: Color32) -> [f32; 4] {
    let premultiplied = premultiplied_rgba(color);
    let alpha = premultiplied[3];
    if alpha <= f32::EPSILON {
        return [0.0; 4];
    }
    [
        premultiplied[0] / alpha,
        premultiplied[1] / alpha,
        premultiplied[2] / alpha,
        alpha,
    ]
}

fn color_from_premultiplied(channels: [f32; 4]) -> Color32 {
    Color32::from_rgba_premultiplied(
        (channels[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (channels[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (channels[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (channels[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn color_from_straight(channels: [f32; 4]) -> Color32 {
    let alpha = channels[3].clamp(0.0, 1.0);
    color_from_premultiplied([
        channels[0].clamp(0.0, 1.0) * alpha,
        channels[1].clamp(0.0, 1.0) * alpha,
        channels[2].clamp(0.0, 1.0) * alpha,
        alpha,
    ])
}

// CSS interpole les dégradés en RGBA prémultiplié, et non en couleur droite.
fn mix_css(first: Color32, second: Color32, amount: f32) -> Color32 {
    let amount = amount.clamp(0.0, 1.0);
    let a = premultiplied_rgba(first);
    let b = premultiplied_rgba(second);
    color_from_premultiplied([
        lerp(a[0], b[0], amount),
        lerp(a[1], b[1], amount),
        lerp(a[2], b[2], amount),
        lerp(a[3], b[3], amount),
    ])
}

fn over(front: Color32, back: Color32) -> Color32 {
    let front = premultiplied_rgba(front);
    let back = premultiplied_rgba(back);
    color_from_premultiplied([
        front[0] + back[0] * (1.0 - front[3]),
        front[1] + back[1] * (1.0 - front[3]),
        front[2] + back[2] * (1.0 - front[3]),
        front[3] + back[3] * (1.0 - front[3]),
    ])
}

fn linear_position(point: Pos2, bounds: Rect, angle_degrees: f32) -> f32 {
    let angle = angle_degrees.to_radians();
    let direction = Vec2::new(angle.sin(), -angle.cos());
    let centered = point - bounds.center();
    let denominator = (bounds.width() * direction.x).abs() + (bounds.height() * direction.y).abs();
    if denominator <= f32::EPSILON {
        return 0.0;
    }
    (0.5 + centered.dot(direction) / denominator).clamp(0.0, 1.0)
}

fn sample_linear(point: Pos2, bounds: Rect, angle: f32, stops: &[GradientStop]) -> Color32 {
    let position = linear_position(point, bounds, angle);
    if position <= stops[0].at {
        return stops[0].color;
    }
    for pair in stops.windows(2) {
        let first = pair[0];
        let second = pair[1];
        if position <= second.at {
            let width = (second.at - first.at).max(f32::EPSILON);
            return mix_css(first.color, second.color, (position - first.at) / width);
        }
    }
    stops[stops.len() - 1].color
}

fn sample_radial(point: Pos2, bounds: Rect, gradient: RadialGradient) -> Color32 {
    let center = Pos2::new(
        bounds.left() + bounds.width() * gradient.center_x,
        bounds.top() + bounds.height() * gradient.center_y,
    );
    let maximum_distance = [
        bounds.left_top(),
        bounds.right_top(),
        bounds.right_bottom(),
        bounds.left_bottom(),
    ]
    .into_iter()
    .map(|corner| corner.distance(center))
    .fold(0.0_f32, f32::max)
    .max(1.0);
    let distance = point.distance(center) / maximum_distance;
    if distance >= gradient.radius {
        Color32::TRANSPARENT
    } else {
        gradient
            .color
            .gamma_multiply(1.0 - distance / gradient.radius)
    }
}

fn paint_gradient_points(
    painter: &egui::Painter,
    points: &[Pos2],
    bounds: Rect,
    color_at: impl Fn(Pos2) -> Color32,
) {
    paint_gradient_points_around(painter, points, bounds.center(), color_at);
}

fn paint_gradient_points_around(
    painter: &egui::Painter,
    points: &[Pos2],
    center: Pos2,
    color_at: impl Fn(Pos2) -> Color32,
) {
    const RINGS: usize = 8;
    if points.len() < 3 {
        return;
    }
    let count = points.len();
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color_at(center));
    for ring in 1..=RINGS {
        let scale = ring as f32 / RINGS as f32;
        for point in points {
            let position = center + (*point - center) * scale;
            mesh.colored_vertex(position, color_at(position));
        }
    }
    for index in 0..count {
        mesh.add_triangle(0, 1 + index as u32, 1 + ((index + 1) % count) as u32);
    }
    for ring in 1..RINGS {
        let inner = 1 + (ring - 1) * count;
        let outer = 1 + ring * count;
        for index in 0..count {
            let next = (index + 1) % count;
            let a = (inner + index) as u32;
            let b = (inner + next) as u32;
            let c = (outer + index) as u32;
            let d = (outer + next) as u32;
            mesh.add_triangle(a, c, d);
            mesh.add_triangle(a, d, b);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

#[allow(clippy::too_many_arguments)]
fn paint_gradient_rect(
    ui: &mut egui::Ui,
    rect: Rect,
    rounding: Rounding,
    angle: f32,
    stops: &[GradientStop],
    radial: Option<RadialGradient>,
    border: Stroke,
) {
    let points = rounded_rect_points(rect, rounding, 0.0);
    paint_gradient_points(ui.painter(), &points, rect, |point| {
        let linear = sample_linear(point, rect, angle, stops);
        radial.map_or(linear, |gradient| {
            over(sample_radial(point, rect, gradient), linear)
        })
    });
    if border != Stroke::NONE {
        ui.painter().add(egui::Shape::Path(egui::epaint::PathShape {
            points,
            closed: true,
            fill: Color32::TRANSPARENT,
            stroke: border,
        }));
    }
}

fn paint_solid_round_rect(
    ui: &mut egui::Ui,
    rect: Rect,
    rounding: Rounding,
    angle: f32,
    fill: Color32,
    border: Stroke,
) {
    let points = rounded_rect_points(rect, rounding, angle);
    ui.painter().add(egui::Shape::convex_polygon(
        points.clone(),
        fill,
        Stroke::NONE,
    ));
    if border != Stroke::NONE {
        ui.painter().add(egui::Shape::Path(egui::epaint::PathShape {
            points,
            closed: true,
            fill: Color32::TRANSPARENT,
            stroke: border,
        }));
    }
}

fn paint_control_shadow(
    ui: &mut egui::Ui,
    rect: Rect,
    rounding: Rounding,
    color: Color32,
    blur: f32,
    offset: Vec2,
) {
    const LAYERS: usize = 12;
    for layer in (0..LAYERS).rev() {
        let amount = (layer + 1) as f32 / LAYERS as f32;
        let expansion = blur * amount;
        let opacity = 0.025 + 0.12 * (1.0 - amount);
        ui.painter().rect(
            rect.expand(expansion).translate(offset),
            Rounding {
                nw: rounding.nw + expansion,
                ne: rounding.ne + expansion,
                sw: rounding.sw + expansion,
                se: rounding.se + expansion,
            },
            color.gamma_multiply(opacity),
            Stroke::NONE,
        );
    }
}

fn paint_inner_shadow(
    ui: &mut egui::Ui,
    rect: Rect,
    rounding: Rounding,
    color: Color32,
    blur: f32,
    offset: Vec2,
) {
    const LAYERS: usize = 8;
    let painter = ui.painter().with_clip_rect(rect);
    for layer in 0..LAYERS {
        let amount = (layer + 1) as f32 / LAYERS as f32;
        let inset = blur * amount;
        painter.rect(
            rect.shrink(inset * 0.5).translate(offset * (1.0 - amount)),
            Rounding::same(
                (rounding
                    .nw
                    .max(rounding.ne)
                    .max(rounding.sw)
                    .max(rounding.se)
                    - inset * 0.5)
                    .max(0.0),
            ),
            Color32::TRANSPARENT,
            Stroke::new(
                (blur / LAYERS as f32).max(1.0),
                color.gamma_multiply(0.08 + 0.18 * (1.0 - amount)),
            ),
        );
    }
}

#[cfg(test)]
mod tests;

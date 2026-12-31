#[cfg(target_os = "linux")]
mod input_access;
mod pointer_frame;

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
    panel::{attached_panel_rounding, PanelKind},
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

    fn position_once(&mut self, ctx: &egui::Context) {
        if self.positioned || !self.viewport_configured || self.native_wayland {
            return;
        }
        let monitor_size = ctx.input(|input| input.viewport().monitor_size);
        if let Some(monitor_size) = monitor_size {
            let initial = Layout::compute(1.0, false);
            // Conserver les 16 px entre le compteur visible et les bords de
            // l'écran. La marge transparente peut dépasser de l'écran.
            let position = initial_viewport_origin(monitor_size, initial);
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
        if actions.start_drag && !self.native_wayland {
            self.cancel_confirmation_for_outside_action();
            // Le déplacement manuel devient la nouvelle référence : ne pas
            // compenser une ancienne cible pendant le glissement natif.
            self.pending_viewport_origin = None;
            self.pending_viewport_started_at = None;
            self.main_anchor = None;
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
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
        let status = self.status.clone().or_else(|| self.warning.clone());
        let visible_rows =
            ranking_view::visible_rows(&self.registry, self.network.network_available());
        let rank = visible_rows
            .iter()
            .find(|row| row.is_self)
            .map(|row| (row.rank, visible_rows.len()));
        let main_view = MainView {
            total: self.total,
            current_badge: self.current_badge,
            status: status.as_deref(),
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
        let confirmation_value = self.confirmation_value.clone();
        let confirmation_error = self.confirmation_error.clone();
        let mut total_edit_value = self.total_edit_value.clone();
        let total_edit_error = self.total_edit_error.clone();
        let total_edit_notice = self.total_edit_notice.clone();
        let mut actions = InterfaceActions::default();
        let displayed_panel = self.v2_ui.panel_state().displayed();
        let switching_from_reset = matches!(
            self.v2_ui.panel_state().destination(),
            Some(PanelKind::Ranking) | Some(PanelKind::Inventory)
        );
        let mut pseudo_edit_value = self.pseudo_edit_value.clone();
        let pseudo_edit_error = self.pseudo_edit_error.clone();
        let pseudo_edit_notice = self.pseudo_edit_notice.clone();
        let mut manual_peer_value = self.manual_peer_value.clone();
        let diagnostic_error = self.diagnostic_error.clone();
        let diagnostic_notice = self.diagnostic_notice.clone();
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
                    clip.max.y = clip.max.y.min(main_rect.top());
                    ui.set_clip_rect(clip);
                    if displayed_panel == Some(PanelKind::Settings) && self.diagnostic_open {
                        let view = DiagnosticView {
                            capture: diagnostic_capture,
                            network: diagnostic_network,
                            manual_peer_value: &mut manual_peer_value,
                            diagnostic_error: diagnostic_error.as_deref(),
                            diagnostic_notice: diagnostic_notice.as_deref(),
                            native_wayland: self.native_wayland,
                        };
                        let diagnostic_actions = ui
                            .scope(|ui| {
                                ui.set_opacity(panel_animation.clamp(0.0, 1.0));
                                show_diagnostic_ui(ui, panel_rect, view)
                            })
                            .inner;
                        actions.merge(diagnostic_actions);
                    } else if matches!(
                        displayed_panel,
                        Some(PanelKind::Ranking) | Some(PanelKind::Inventory)
                    ) {
                        let frame = V2Frame {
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
                                let mut settings =
                                    show_settings_ui(ui, panel_rect, settings_view, &self.renderer);
                                settings.apply_pseudo = show_pseudo_row(
                                    ui,
                                    panel_rect,
                                    &mut pseudo_edit_value,
                                    pseudo_edit_error.as_deref(),
                                    pseudo_edit_notice.as_deref(),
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
                                            error: total_edit_error.as_deref(),
                                            notice: total_edit_notice.as_deref(),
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
                                &confirmation_value,
                                confirmation_error.as_deref(),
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
        let filtered_value = sanitize_confirmation_value(&confirmation_value);
        if filtered_value != self.confirmation_value {
            self.confirmation_error = None;
        }
        self.confirmation_value = filtered_value;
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

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
        self.position_once(ctx);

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
        self.sync_viewport(ctx, layout);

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
            || (0.0..1.0).contains(&cover_linear)
            || (0.0..1.0).contains(&toggle_animation)
            || (0.0..1.0).contains(&tier_sounds_linear)
            || badge_animating
            || beacon_animating;
        let halo_animating = self
            .current_badge
            .is_some_and(|index| BADGES[index].rarity != BadgeRarity::Classic);
        if let Some(handle) = self.network.handle.as_ref() {
            handle.set_panel_open(self.v2_ui.ranking_polling_open());
        }
        if fast_animation {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if halo_animating {
            // Environ 30 images/s pour une lumière vivante, sans solliciter
            // le GPU en continu pour les badges Classiques.
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            // Le réseau et l'expiration du taux ne passent pas par un événement
            // egui : un réveil borné est nécessaire même sans clic utilisateur.
            let delay = if self.v2_ui.ranking_polling_open() || self.diagnostic_open {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(1)
            };
            ctx.request_repaint_after(delay);
        }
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
    let corner_top = 20.0 * (1.0 - view.options_animation);
    let rounding = Rounding {
        nw: corner_top,
        ne: corner_top,
        sw: 20.0,
        se: 20.0,
    };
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
) -> InterfaceActions {
    let mut actions = InterfaceActions::default();
    let rounding = attached_panel_rounding(20.0);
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
            Rounding {
                nw: 18.0,
                ne: 18.0,
                sw: 0.0,
                se: 0.0,
            },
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

fn diagnostic_text(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(color)).wrap(true));
}

fn diagnostic_heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(text).size(11.0).color(HAIR).strong()).wrap(true));
    ui.add_space(4.0);
}

fn diagnostic_scroll(ui: &mut egui::Ui, body_rect: Rect, content: impl FnOnce(&mut egui::Ui)) {
    let visible = ui.clip_rect().intersect(body_rect);
    ui.set_clip_rect(visible);
    ui.set_max_size(body_rect.size());
    let scroll = egui::ScrollArea::vertical()
        .id_source("diagnostic_body")
        .max_height(body_rect.height())
        .auto_shrink([false, false]);
    scroll.show(ui, |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(visible));
        content(ui);
    });
}

#[allow(clippy::too_many_lines)]
fn show_diagnostic_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    view: DiagnosticView<'_>,
) -> InterfaceActions {
    let DiagnosticView {
        capture,
        network,
        manual_peer_value,
        diagnostic_error,
        diagnostic_notice,
        native_wayland,
    } = view;
    let mut actions = InterfaceActions::default();
    let rounding = attached_panel_rounding(20.0);
    ui.set_clip_rect(ui.clip_rect().intersect(panel_rect));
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
        None,
        Stroke::new(1.0_f32, PINK),
    );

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
        "Diagnostic",
        17.0,
        850,
        WHITE,
        0.0,
    );
    let close_rect = Rect::from_center_size(
        Pos2::new(header_rect.right() - 30.0, header_rect.center().y),
        Vec2::splat(32.0),
    );
    let close_response = ui
        .interact(close_rect, Id::new("v05_close_diagnostic"), Sense::click())
        .on_hover_text("Revenir aux Paramètres");
    if close_response.clicked() {
        actions.close_diagnostic = true;
    }
    paint_close_icon(ui, close_rect, MUTED);
    paint_focus(ui, close_rect, &close_response, Rounding::same(8.0));

    let drag_rect = Rect::from_min_max(
        header_rect.min,
        Pos2::new(close_rect.left() - 8.0, header_rect.bottom()),
    );
    let drag_response = ui.interact(
        drag_rect,
        Id::new("v05_diagnostic_drag"),
        if native_wayland {
            Sense::hover()
        } else {
            Sense::drag()
        },
    );
    actions.start_drag = drag_response.drag_started() && !native_wayland;

    let body_rect = Rect::from_min_max(
        Pos2::new(panel_rect.left() + 19.0, header_rect.bottom() + 10.0),
        Pos2::new(panel_rect.right() - 19.0, panel_rect.bottom() - 42.0),
    );
    ui.allocate_ui_at_rect(body_rect, |ui| {
        diagnostic_scroll(ui, body_rect, |ui| {
            diagnostic_heading(ui, "CAPTURE PHYSIQUE");
            match capture.as_ref() {
                Some(status) => {
                    let backend = if status.active {
                        "Backend actif"
                    } else {
                        "Backend configuré"
                    };
                    diagnostic_text(ui, &format!("{backend} : {}", status.backend), TEXT);
                    let (state, state_color) = if status.active {
                        if status.errors.is_empty() {
                            ("État : capture active.", HAIR)
                        } else {
                            ("État : capture partielle. Un pointeur est inaccessible.", ERROR)
                        }
                    } else if status.errors.is_empty() {
                        ("État : surveillance à chaud active, aucun pointeur détecté.", MUTED)
                    } else {
                        ("État : inactive. Aucun pointeur candidat accessible.", ERROR)
                    };
                    diagnostic_text(ui, state, state_color);
                    if !status.active && status.errors.is_empty() {
                        ui.label("Branchez une souris. La détection reste automatique.");
                    }
                    #[cfg(windows)]
                    if !status.active && status.can_retry {
                        ui.label("Autoriser Strike Counter à relancer la capture des clics ?");
                    }
                    #[cfg(target_os = "linux")]
                    {
                        let denied = status
                            .errors
                            .iter()
                            .any(|error| error.contains("Pointeur détecté, accès refusé"));
                        let offer = denied || (!status.active && !status.scanning);
                        actions.retry_capture |= input_access::show(ui, offer);
                    }
                    diagnostic_text(
                        ui,
                        "Règle du domaine : 1 clic physique = +1 réel et +1 virtuel, sans clic d’IHM ajouté.",
                        MUTED,
                    );
                    if status.devices.is_empty() {
                        diagnostic_text(ui, "Périphériques capturés : aucun.", MUTED);
                    } else {
                        diagnostic_text(ui, "Périphériques capturés :", TEXT);
                        for device in &status.devices {
                            diagnostic_text(ui, &format!("• {device}"), TEXT);
                        }
                    }
                    for error in &status.errors {
                        diagnostic_text(ui, error, ERROR);
                    }
                    ui.add_space(6.0);
                    if ui
                        .add_enabled(
                            status.can_retry,
                            egui::Button::new(if cfg!(windows) {
                                "Autoriser et réessayer"
                            } else {
                                "Réessayer la détection"
                            }),
                        )
                        .clicked()
                    {
                        actions.retry_capture = true;
                    }
                }
                None => {
                    diagnostic_text(
                        ui,
                        "Capture désactivée ou indisponible. Aucun backend actif n’est déclaré.",
                        ERROR,
                    );
                }
            }

            ui.add_space(10.0);
            ui.separator();
            diagnostic_heading(ui, "RÉSEAU LOCAL");
            match network.as_ref() {
                Some(diagnostic) => {
                    let mut choice = diagnostic.preferred;
                    egui::ComboBox::from_id_source("lan_interface")
                        .selected_text(
                            choice.map_or_else(|| "Automatique".into(), |ip| ip.to_string()),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut choice, None, "Automatique");
                            for ip in &diagnostic.interfaces {
                                ui.selectable_value(&mut choice, Some(*ip), ip.to_string());
                            }
                        });
                    if choice != diagnostic.preferred {
                        actions.interface = Some(choice);
                    }
                    if choice.is_some_and(|ip| !diagnostic.interfaces.contains(&ip)) {
                        ui.label("Interface absente. Repli automatique temporaire.");
                    }
                    if let Some(age) = diagnostic.sync_age {
                        ui.label(format!("Dernière synchronisation HTTP il y a {age} s"));
                    } else {
                        ui.label("Aucun échange HTTP validé sur ce réseau.");
                    }
                    diagnostic_text(
                        ui,
                        &format!(
                            "Adresse HTTP locale : {}:{}",
                            diagnostic.local_addr, diagnostic.local_port
                        ),
                        TEXT,
                    );
                    diagnostic_text(
                        ui,
                        &format!("Découverte : {}", diagnostic.mode.label()),
                        TEXT,
                    );
                    if let Some(address) = diagnostic.mdns_local {
                        diagnostic_text(ui, &format!("Socket mDNS local : {address}"), MUTED);
                    }
                    diagnostic_text(
                        ui,
                        if diagnostic.available {
                            "Runtime réseau : disponible."
                        } else {
                            "Runtime réseau : dégradé ou arrêté. Le comptage local continue."
                        },
                        if diagnostic.available { HAIR } else { ERROR },
                    );
                    if let Some(reason) = diagnostic.fallback_reason.as_deref() {
                        diagnostic_text(ui, &format!("Raison du repli : {reason}"), ERROR);
                    }
                    diagnostic_text(
                        ui,
                        &format!("Pairs manuels dans cette session : {}", diagnostic.manual_peers),
                        MUTED,
                    );
                    diagnostic_text(
                        ui,
                        "Secours manuel : sur l’autre PC, relever son adresse HTTP locale ci-dessus, puis saisir IPv4:port ici. Validation HTTP et protocole requises. Pair non persisté.",
                        MUTED,
                    );
                    ui.add_space(5.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut *manual_peer_value)
                            .desired_width((body_rect.width() - 12.0).max(80.0))
                            .hint_text("192.168.1.20:43127"),
                    );
                    ui.add_space(5.0);
                    if ui.add(egui::Button::new("Valider et ajouter")).clicked() {
                        actions.add_manual_peer = true;
                    }
                }
                None => {
                    diagnostic_text(
                        ui,
                        "Runtime réseau indisponible. Le comptage et le classement local restent utilisables ; l’ajout manuel est désactivé.",
                        ERROR,
                    );
                }
            }
        });
    });

    if let Some(message) = diagnostic_error.or(diagnostic_notice) {
        paint_text(
            ui,
            Pos2::new(panel_rect.center().x, panel_rect.bottom() - 19.0),
            egui::Align2::CENTER_CENTER,
            &shorten(message, 82),
            10.0,
            500,
            if diagnostic_error.is_some() {
                ERROR
            } else {
                HAIR
            },
            0.0,
        );
    }
    actions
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

#[derive(Clone, Copy, Debug, PartialEq)]
struct ResetTrayLayout {
    viewport: Rect,
    tray: Rect,
    message: Rect,
    display: Rect,
    keypad: Rect,
    confirm: Rect,
}

fn reset_tray_layout(panel_rect: Rect, animation: f32) -> ResetTrayLayout {
    let animation = animation.clamp(0.0, 1.0);
    let viewport = Rect::from_min_size(
        Pos2::new(panel_rect.left(), panel_rect.bottom() - RESET_TRAY_HEIGHT),
        Vec2::new(panel_rect.width(), RESET_TRAY_HEIGHT),
    );
    // Le tiroir est clippé par le bord inférieur du panneau. Il semble ainsi
    // sortir de la jonction avec le compteur, sans fente ni fenêtre popup.
    let tray = Rect::from_min_size(
        viewport.min + Vec2::new(19.0, 250.0 * (1.0 - animation)),
        Vec2::new((panel_rect.width() - 38.0).max(0.0), RESET_TRAY_HEIGHT),
    );
    let content_x = tray.left() + 8.0;
    let content_width = (tray.width() - 16.0).max(0.0);
    let message = Rect::from_min_size(
        Pos2::new(content_x, tray.top() + 7.0),
        Vec2::new(content_width, 13.0),
    );
    let display = Rect::from_min_size(
        Pos2::new(content_x, message.bottom() + 3.0),
        Vec2::new(content_width, 45.0),
    );
    let keyboard_y = display.bottom() + 7.0;
    let confirm_width = 90.0;
    let gap = 10.0;
    let keypad = Rect::from_min_size(
        Pos2::new(content_x, keyboard_y),
        Vec2::new((content_width - gap - confirm_width).max(0.0), 154.0),
    );
    let confirm = Rect::from_min_size(
        Pos2::new(keypad.right() + gap, keyboard_y),
        Vec2::new(confirm_width, 154.0),
    );
    ResetTrayLayout {
        viewport,
        tray,
        message,
        display,
        keypad,
        confirm,
    }
}

fn reset_key_rect(layout: &ResetTrayLayout, index: usize) -> Rect {
    assert!(index < 11);
    let gap = 6.0;
    let key_width = (layout.keypad.width() - 2.0 * gap) / 3.0;
    let key_height = (layout.keypad.height() - 3.0 * gap) / 4.0;
    let (column, row, column_span) = match index {
        0..=8 => (index % 3, index / 3, 1),
        9 => (0, 3, 2),
        10 => (2, 3, 1),
        _ => unreachable!(),
    };
    Rect::from_min_size(
        layout.keypad.min
            + Vec2::new(
                column as f32 * (key_width + gap),
                row as f32 * (key_height + gap),
            ),
        Vec2::new(
            key_width * column_span as f32 + gap * (column_span - 1) as f32,
            key_height,
        ),
    )
}

fn show_reset_tray_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    value: &str,
    error: Option<&str>,
    reset_in_flight: bool,
    confirming: bool,
    animation: f32,
) -> InterfaceActions {
    let mut actions = InterfaceActions::default();
    let layout = reset_tray_layout(panel_rect, animation);
    let clip_rect = ui.clip_rect().intersect(layout.viewport);
    ui.set_clip_rect(clip_rect);
    let interactive = confirming && !reset_in_flight && animation >= 0.999;
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };

    paint_control_shadow(
        ui,
        layout.tray,
        Rounding {
            nw: 13.0,
            ne: 13.0,
            sw: 0.0,
            se: 0.0,
        },
        alpha(Color32::BLACK, 0x99),
        20.0,
        Vec2::new(0.0, -12.0),
    );
    paint_gradient_rect(
        ui,
        layout.tray,
        Rounding {
            nw: 13.0,
            ne: 13.0,
            sw: 0.0,
            se: 0.0,
        },
        145.0,
        &[
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(58, 51, 40),
            },
            GradientStop {
                at: 0.42,
                color: GUNMETAL,
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(44, 37, 29),
            },
        ],
        None,
        Stroke::new(1.0_f32, BRASS),
    );
    ui.scope(|ui| {
        let clip_rect = ui.clip_rect().intersect(layout.tray);
        ui.set_clip_rect(clip_rect);
        let mut y = layout.tray.top() + 2.0;
        while y < layout.tray.bottom() {
            ui.painter().line_segment(
                [
                    Pos2::new(layout.tray.left(), y),
                    Pos2::new(layout.tray.right(), y),
                ],
                Stroke::new(1.0_f32, alpha(WHITE, 0x05)),
            );
            y += 3.0;
        }
    });
    paint_inner_shadow(
        ui,
        layout.tray,
        Rounding {
            nw: 13.0,
            ne: 13.0,
            sw: 0.0,
            se: 0.0,
        },
        alpha(Color32::BLACK, 0x66),
        12.0,
        Vec2::new(0.0, -8.0),
    );
    paint_tray_screw(
        ui,
        Pos2::new(layout.tray.left() + 5.0, layout.tray.top() + 5.0),
    );
    paint_tray_screw(
        ui,
        Pos2::new(layout.tray.right() - 5.0, layout.tray.top() + 5.0),
    );

    let message = error.unwrap_or("entrer le nombre de clique actuel pour confirmer");
    let message_color = if error.is_some() { ERROR } else { BRASS_LIGHT };
    paint_typewriter_text(ui, layout.message, message, 9.0, 700, message_color);
    paint_seven_segment_display(ui, layout.display, value, error.is_some());

    // Ce bloqueur reste présent pendant la rentrée du tiroir afin qu’aucun clic
    // ne traverse vers les anciens contrôles pendant la transition.
    let blocker_rect = layout.tray.intersect(layout.viewport);
    if blocker_rect.is_positive() {
        ui.interact(
            blocker_rect,
            Id::new("v04_reset_tray_blocker"),
            Sense::click(),
        );
    }

    for index in 0..11 {
        let rect = reset_key_rect(&layout, index);
        let response = ui
            .interact(rect, Id::new(("v04_reset_key", index)), sense)
            .on_hover_cursor(if interactive {
                CursorIcon::PointingHand
            } else if reset_in_flight {
                CursorIcon::NotAllowed
            } else {
                CursorIcon::Default
            });
        if response.clicked() && interactive {
            if index < 10 {
                actions.reset_digit = Some(if index == 9 { 0 } else { index as u8 + 1 });
            } else {
                actions.reset_backspace = true;
            }
        }
        let label = if index < 9 {
            (index + 1).to_string()
        } else if index == 9 {
            "0".to_owned()
        } else {
            "BACKSPACE".to_owned()
        };
        paint_reset_key(ui, rect, &label, index == 10, interactive, &response);
    }

    let confirm_response = ui
        .interact(layout.confirm, Id::new("v04_confirm_reset"), sense)
        .on_hover_cursor(if interactive {
            CursorIcon::PointingHand
        } else if reset_in_flight {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Default
        });
    if confirm_response.clicked() && interactive {
        actions.confirm_reset = true;
    }
    paint_confirm_button(ui, layout.confirm, interactive, &confirm_response);
    actions
}

fn paint_tray_screw(ui: &mut egui::Ui, center: Pos2) {
    ui.painter()
        .circle_filled(center, 2.2, Color32::from_rgb(117, 98, 63));
    ui.painter().line_segment(
        [center + Vec2::new(-1.4, -1.4), center + Vec2::new(1.4, 1.4)],
        Stroke::new(0.7_f32, alpha(INK, 0xaa)),
    );
}

fn typewriter_advance(size: f32) -> f32 {
    // Lato reste la police embarquée. Ce pas fixe et ces micro-décalages
    // évoquent une machine à écrire sans ajouter une dépendance de police.
    size * 0.655
}

fn paint_typewriter_text(
    ui: &mut egui::Ui,
    rect: Rect,
    text: &str,
    preferred_size: f32,
    weight: u16,
    color: Color32,
) {
    let count = text.chars().count();
    if count == 0 || rect.width() <= 0.0 {
        return;
    }
    let preferred_width = count as f32 * typewriter_advance(preferred_size);
    let size = if preferred_width > rect.width() {
        (preferred_size * rect.width() / preferred_width).max(5.0)
    } else {
        preferred_size
    };
    let advance = typewriter_advance(size);
    let start_x = rect.center().x - (count as f32 * advance) * 0.5 + advance * 0.5;
    for (index, character) in text.chars().enumerate() {
        let offset_y = match index % 4 {
            0 => -0.45,
            1 => 0.30,
            2 => -0.15,
            _ => 0.45,
        };
        paint_text(
            ui,
            Pos2::new(start_x + index as f32 * advance, rect.center().y + offset_y),
            egui::Align2::CENTER_CENTER,
            &character.to_string(),
            size,
            weight,
            color,
            0.0,
        );
    }
}

fn reset_display_metrics(value_length: usize) -> (usize, f32, f32) {
    let count = 6_usize.max(value_length.min(RESET_MAX_DIGITS));
    let gap = if count > 12 {
        2.0
    } else if count > 8 {
        3.0
    } else {
        8.0
    };
    let scale = (1.0_f32).min((286.0 - gap * (count - 1) as f32) / (count as f32 * 28.0));
    (count, gap, scale)
}

fn paint_seven_segment_display(ui: &mut egui::Ui, rect: Rect, value: &str, error: bool) {
    paint_gradient_rect(
        ui,
        rect,
        Rounding::same(7.0),
        180.0,
        &[
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(42, 28, 19),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(9, 11, 13),
            },
        ],
        None,
        Stroke::new(2.0_f32, Color32::from_rgb(10, 12, 14)),
    );
    paint_inner_shadow(
        ui,
        rect,
        Rounding::same(7.0),
        alpha(Color32::BLACK, 0xaa),
        14.0,
        Vec2::ZERO,
    );

    let value = sanitize_confirmation_value(value);
    let (count, gap, scale) = reset_display_metrics(value.len());
    let digit_size = Vec2::new(28.0 * scale, 38.0 * scale);
    let total_width = count as f32 * digit_size.x + (count - 1) as f32 * gap;
    let start_x = rect.center().x - total_width * 0.5;
    let color = if error { RED_BRIGHT } else { AMBER };
    let bytes = value.as_bytes();
    let leading = count - value.len();
    for index in 0..count {
        let digit_rect = Rect::from_min_size(
            Pos2::new(
                start_x + index as f32 * (digit_size.x + gap),
                rect.center().y - digit_size.y * 0.5,
            ),
            digit_size,
        );
        let digit = if value.is_empty() {
            None
        } else if index < leading {
            Some(0)
        } else {
            Some(bytes[index - leading] - b'0')
        };
        let dim = !value.is_empty() && index < leading;
        paint_seven_digit(ui, digit_rect, digit, color, dim);
    }

    // Reflet de verre et deux vis, comme sur la maquette validée.
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            rect.left_top() + Vec2::new(8.0, 2.0),
            rect.left_top() + Vec2::new(rect.width() * 0.42, 2.0),
            rect.left_bottom() + Vec2::new(rect.width() * 0.20, -2.0),
            rect.left_bottom() + Vec2::new(3.0, -2.0),
        ],
        alpha(WHITE, 0x12),
        Stroke::NONE,
    ));
    paint_tray_screw(ui, Pos2::new(rect.left() + 5.0, rect.top() + 5.0));
    paint_tray_screw(ui, Pos2::new(rect.right() - 5.0, rect.top() + 5.0));
}

fn paint_seven_digit(ui: &mut egui::Ui, rect: Rect, digit: Option<u8>, color: Color32, dim: bool) {
    const SEGMENTS: [[bool; 7]; 10] = [
        [true, true, true, true, true, true, false],     // 0
        [false, true, true, false, false, false, false], // 1
        [true, true, false, true, true, false, true],    // 2
        [true, true, true, true, false, false, true],    // 3
        [false, true, true, false, false, true, true],   // 4
        [true, false, true, true, false, true, true],    // 5
        [true, false, true, true, true, true, true],     // 6
        [true, true, true, false, false, false, false],  // 7
        [true, true, true, true, true, true, true],      // 8
        [true, true, true, true, false, true, true],     // 9
    ];
    let unit = rect.width() / 28.0;
    let segment_rects = [
        Rect::from_min_size(
            rect.min + Vec2::new(5.0 * unit, 0.0),
            Vec2::new(18.0 * unit, 4.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(24.0 * unit, 4.0 * unit),
            Vec2::new(4.0 * unit, 14.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(24.0 * unit, 20.0 * unit),
            Vec2::new(4.0 * unit, 14.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(5.0 * unit, 34.0 * unit),
            Vec2::new(18.0 * unit, 4.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(0.0, 20.0 * unit),
            Vec2::new(4.0 * unit, 14.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(0.0, 4.0 * unit),
            Vec2::new(4.0 * unit, 14.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(5.0 * unit, 17.0 * unit),
            Vec2::new(18.0 * unit, 4.0 * unit),
        ),
    ];
    let opacity = if dim { 0.13 } else { 1.0 };
    for (index, segment_rect) in segment_rects.into_iter().enumerate() {
        let active = digit.is_some_and(|digit| SEGMENTS[digit as usize][index]);
        let segment_color = if active {
            color.gamma_multiply(0.92 * opacity)
        } else {
            alpha(color, 0x0e).gamma_multiply(opacity)
        };
        if active && !dim {
            paint_segment(ui, segment_rect.expand(1.2), index, alpha(color, 0x24));
        }
        paint_segment(ui, segment_rect, index, segment_color);
    }
}

fn paint_segment(ui: &mut egui::Ui, rect: Rect, index: usize, color: Color32) {
    let horizontal = matches!(index, 0 | 3 | 6);
    let thickness = if horizontal {
        rect.height()
    } else {
        rect.width()
    };
    let inset = (thickness * 0.55)
        .min(rect.width() * 0.25)
        .min(rect.height() * 0.25);
    let points = if horizontal {
        vec![
            Pos2::new(rect.left() + inset, rect.top()),
            Pos2::new(rect.right() - inset, rect.top()),
            Pos2::new(rect.right(), rect.center().y),
            Pos2::new(rect.right() - inset, rect.bottom()),
            Pos2::new(rect.left() + inset, rect.bottom()),
            Pos2::new(rect.left(), rect.center().y),
        ]
    } else {
        vec![
            Pos2::new(rect.center().x, rect.top()),
            Pos2::new(rect.right(), rect.top() + inset),
            Pos2::new(rect.right(), rect.bottom() - inset),
            Pos2::new(rect.center().x, rect.bottom()),
            Pos2::new(rect.left(), rect.bottom() - inset),
            Pos2::new(rect.left(), rect.top() + inset),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

fn paint_reset_key(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    backspace: bool,
    interactive: bool,
    response: &egui::Response,
) {
    let pressed = interactive && response.is_pointer_button_down_on();
    let painted = rect.translate(Vec2::new(0.0, if pressed { 3.0 } else { 0.0 }));
    let opacity = if interactive { 1.0 } else { 0.62 };
    ui.painter().rect(
        Rect::from_min_size(
            painted.min + Vec2::new(0.0, if pressed { 0.0 } else { 3.0 }),
            painted.size(),
        ),
        Rounding::same(5.0),
        alpha(Color32::BLACK, 0xbb).gamma_multiply(opacity),
        Stroke::NONE,
    );
    let hovered = interactive && response.hovered();
    let top = if hovered {
        Color32::from_rgb(90, 87, 75)
    } else {
        KEY_FACE
    };
    paint_gradient_rect(
        ui,
        painted,
        Rounding::same(5.0),
        180.0,
        &[
            GradientStop {
                at: 0.0,
                color: top.gamma_multiply(opacity),
            },
            GradientStop {
                at: 0.58,
                color: Color32::from_rgb(36, 40, 42).gamma_multiply(opacity),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(23, 27, 29).gamma_multiply(opacity),
            },
        ],
        None,
        Stroke::new(
            1.0_f32,
            if hovered { BRASS_LIGHT } else { BRASS }.gamma_multiply(opacity),
        ),
    );
    paint_inner_shadow(
        ui,
        painted,
        Rounding::same(5.0),
        alpha(WHITE, 0x38).gamma_multiply(opacity),
        1.0,
        Vec2::new(0.0, 1.0),
    );
    paint_typewriter_text(
        ui,
        painted,
        label,
        if backspace { 8.0 } else { 16.0 },
        700,
        if backspace { AMBER } else { TYPEWRITER_INK }.gamma_multiply(opacity),
    );
    paint_focus(ui, rect, response, Rounding::same(5.0));
}

fn paint_confirm_button(
    ui: &mut egui::Ui,
    rect: Rect,
    interactive: bool,
    response: &egui::Response,
) {
    let pressed = interactive && response.is_pointer_button_down_on();
    let painted = rect.translate(Vec2::new(0.0, if pressed { 4.0 } else { 0.0 }));
    let opacity = if interactive { 1.0 } else { 0.62 };
    paint_control_shadow(
        ui,
        painted,
        Rounding::same(8.0),
        alpha(Color32::BLACK, 0x88).gamma_multiply(opacity),
        14.0,
        Vec2::new(0.0, 8.0),
    );
    ui.painter().rect(
        painted,
        Rounding::same(8.0),
        WARNING_YELLOW.gamma_multiply(opacity),
        Stroke::NONE,
    );
    let hovered = interactive && response.hovered();
    let offset = if hovered {
        (ui.input(|input| input.time) as f32 * 26.0) % 26.0
    } else {
        0.0
    };
    ui.scope(|ui| {
        let clip_rect = ui.clip_rect().intersect(painted);
        ui.set_clip_rect(clip_rect);
        for index in -8..16 {
            let x = painted.left() + index as f32 * 26.0 + offset;
            ui.painter().line_segment(
                [
                    Pos2::new(x, painted.bottom() + 12.0),
                    Pos2::new(x + painted.height() + 24.0, painted.top() - 12.0),
                ],
                Stroke::new(
                    13.0_f32,
                    Color32::from_rgb(23, 25, 29).gamma_multiply(opacity),
                ),
            );
        }
    });
    ui.painter().rect(
        painted,
        Rounding::same(8.0),
        Color32::TRANSPARENT,
        Stroke::new(3.0_f32, WARNING_YELLOW.gamma_multiply(opacity)),
    );
    ui.painter().rect(
        painted.shrink(4.0),
        Rounding::same(5.0),
        Color32::TRANSPARENT,
        Stroke::new(2.0_f32, alpha(INK, 0xee).gamma_multiply(opacity)),
    );
    let label_rect = Rect::from_center_size(
        painted.center(),
        Vec2::new((painted.width() - 10.0).max(0.0), 48.0),
    );
    ui.painter().rect(
        label_rect,
        Rounding::same(2.0),
        alpha(Color32::from_rgb(10, 11, 12), 0xee).gamma_multiply(opacity),
        Stroke::new(
            1.0_f32,
            alpha(Color32::from_rgb(255, 225, 105), 0x6b).gamma_multiply(opacity),
        ),
    );
    paint_typewriter_text(
        ui,
        label_rect,
        "CONFIRMER",
        12.0,
        900,
        Color32::from_rgb(255, 225, 105).gamma_multiply(opacity),
    );
    paint_focus(ui, rect, response, Rounding::same(8.0));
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

fn badge_ease(animation: f32) -> f32 {
    let opacity = animation.clamp(0.0, 1.0);
    1.0 - (1.0 - opacity).powi(3)
}

fn paint_badge(ui: &mut egui::Ui, rect: Rect, texture: &egui::TextureHandle, animation: f32) {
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

fn normal_badge_name_preferred_font_size(badge_rect: Rect) -> Option<f32> {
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

fn paint_badge_name(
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
struct HaloStyle {
    color: Color32,
    radius: f32,
    strength: f32,
    border_strength: f32,
    drift: f32,
    pulse: f32,
    speed: f32,
    phase_offset: f32,
}

fn halo_style(badge: &Badge) -> Option<HaloStyle> {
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

fn halo_motion(style: HaloStyle, now: f64) -> (Vec2, f32) {
    let phase = now as f32 * style.speed * std::f32::consts::TAU + style.phase_offset;
    let offset = Vec2::new(
        phase.sin() * style.drift,
        (phase * 0.83 + 1.4).cos() * style.drift * 0.65,
    );
    let pulse = 1.0 + (phase * 1.37 + 0.6).sin() * style.pulse;
    (offset, pulse)
}

fn paint_badge_halo(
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

fn rounded_rect_points(rect: Rect, rounding: Rounding, angle: f32) -> Vec<Pos2> {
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
mod tests {
    use super::*;

    fn shared_v2(total: u64) -> SharedV2 {
        let mut state = crate::core::v2::DomainState::new(7);
        if total > 0 {
            state
                .adjust_virtual(i128::from(total), crate::rate::RateTime::new(0, 0))
                .unwrap();
        }
        let preparation = state
            .begin_save(crate::rate::RateTime::new(1, 1))
            .unwrap()
            .unwrap();
        state.complete_save(&preparation.ticket, true).unwrap();
        SharedV2::new(state, crate::runtime::MonotonicClock::new()).unwrap()
    }

    #[test]
    fn synchronization_intervals_are_due_once_and_not_on_every_frame() {
        assert!(interval_elapsed(None, 10.0, DOMAIN_SYNC_INTERVAL));
        assert!(!interval_elapsed(Some(10.0), 10.016, DOMAIN_SYNC_INTERVAL));
        assert!(!interval_elapsed(Some(10.0), 10.249, DOMAIN_SYNC_INTERVAL));
        assert!(interval_elapsed(Some(10.0), 10.250, DOMAIN_SYNC_INTERVAL));
        assert!(interval_elapsed(Some(10.0), 11.0, REGISTRY_SYNC_CLOSED));
    }

    #[test]
    fn startup_waits_for_scan_and_skips_active_or_disabled_capture() {
        assert_eq!(startup_capture_prompt(None), Some(false));
        let mut status = CaptureStatus {
            scanning: true,
            ..CaptureStatus::default()
        };
        assert_eq!(startup_capture_prompt(Some(&status)), None);
        status.scanning = false;
        assert_eq!(startup_capture_prompt(Some(&status)), Some(true));
        status.errors.push("Permission denied".into());
        assert_eq!(startup_capture_prompt(Some(&status)), Some(true));
        status.active = true;
        assert_eq!(startup_capture_prompt(Some(&status)), Some(false));
    }

    #[test]
    fn diagnostic_actions_survive_interface_merge() {
        let mut actions = InterfaceActions {
            open_diagnostic: true,
            ..InterfaceActions::default()
        };
        actions.merge(InterfaceActions {
            retry_capture: true,
            add_manual_peer: true,
            ..InterfaceActions::default()
        });
        assert!(actions.open_diagnostic);
        assert!(actions.retry_capture);
        assert!(actions.add_manual_peer);
        assert!(!actions.close_diagnostic);

        actions.merge(InterfaceActions {
            close_diagnostic: true,
            ..InterfaceActions::default()
        });
        assert!(actions.close_diagnostic);
    }

    #[test]
    fn badge_animation_key_comes_from_the_domain_badge_index() {
        assert_eq!(badge_animation_key_for_index(None), 0);
        assert_eq!(badge_animation_key_for_index(Some(0)), 1);
        assert_eq!(badge_animation_key_for_index(Some(18)), 19);
    }

    #[test]
    fn validated_dimensions_are_exact() {
        assert_eq!(NORMAL_SIZE, Vec2::new(360.0, 202.0));
        assert_eq!(COMPACT_SIZE, Vec2::new(250.0, 80.0));
        assert_eq!(SETTINGS_SIZE, Vec2::new(360.0, 614.0));
        assert_eq!(SETTINGS_CONFIRM_SIZE, Vec2::new(360.0, 752.0));
        assert_eq!(RESET_TRAY_HEIGHT, 240.0);
        assert_eq!(RESET_MAX_DIGITS, 20);
        assert_eq!(SHADOW_MARGIN, 64.0);
        assert_eq!(with_shadow_margins(NORMAL_SIZE), Vec2::new(488.0, 330.0));
        assert_eq!(with_shadow_margins(COMPACT_SIZE), Vec2::new(378.0, 208.0));
        assert_eq!(
            with_shadow_margins(Vec2::new(360.0, 816.0)),
            Vec2::new(488.0, 944.0)
        );
        assert_eq!(
            with_shadow_margins(Vec2::new(360.0, 954.0)),
            Vec2::new(488.0, 1082.0)
        );
        assert_eq!(
            with_shadow_margins(Vec2::new(360.0, 832.0)),
            Vec2::new(488.0, 960.0)
        );
        assert_eq!(GEAR_SIZE, 38.0);
        assert_eq!(OPEN_HERE_SIZE, Vec2::new(104.0, 32.0));
        assert_eq!(HINGE_SCREW_OFFSETS, [9.5, 32.5]);
        assert_eq!(HINGE_SCREW_CENTER_Y, 8.5);
        let compact = Rect::from_min_size(Pos2::ZERO, COMPACT_SIZE);
        assert_eq!(compact_layout(compact, false).text_rect.width(), 136.0);
        assert_eq!(compact_layout(compact, true).text_rect.width(), 78.0);
        assert_eq!(COMPACT_BADGE_SIZE, 64.0);
        assert_eq!(NORMAL_BADGE_SIZE, 128.0);
    }

    #[test]
    fn closed_layouts_match_the_mockup() {
        let normal = Layout::compute(1.0, false);
        assert_eq!(normal.viewport_size, Vec2::new(488.0, 330.0));
        assert_eq!(normal.main_size, NORMAL_SIZE);
        assert_eq!(normal.main_offset, Vec2::splat(SHADOW_MARGIN));
        let compact = Layout::compute(0.0, false);
        assert_eq!(compact.viewport_size, Vec2::new(378.0, 208.0));
        assert_eq!(compact.main_size, COMPACT_SIZE);
        assert_eq!(compact.main_offset, Vec2::splat(SHADOW_MARGIN));
    }

    #[test]
    fn initial_position_preserves_the_visible_screen_margin() {
        let layout = Layout::compute(1.0, false);
        let monitor_size = Vec2::new(1920.0, 1080.0);
        let origin = initial_viewport_origin(monitor_size, layout);
        let main = main_rect_at(origin, layout);
        assert_eq!(origin, Pos2::new(1480.0, 798.0));
        assert_eq!(main.right(), monitor_size.x - SCREEN_MARGIN);
        assert_eq!(main.bottom(), monitor_size.y - SCREEN_MARGIN);
        assert_eq!(
            origin.x + layout.viewport_size.x - monitor_size.x,
            SHADOW_MARGIN - SCREEN_MARGIN
        );
        assert_eq!(
            origin.y + layout.viewport_size.y - monitor_size.y,
            SHADOW_MARGIN - SCREEN_MARGIN
        );
    }

    #[test]
    fn open_layouts_keep_the_main_window_anchored() {
        for mode_animation in [0.0, 1.0] {
            let closed = Layout::compute(mode_animation, false);
            let opened = Layout::compute(mode_animation, true);
            let closed_origin = Pos2::new(500.0, 400.0);
            let closed_main = main_rect_at(closed_origin, closed);
            let anchor = MainAnchor {
                center_x: closed_main.center().x,
                bottom_y: closed_main.bottom(),
            };
            let opened_origin = viewport_origin(anchor, opened);
            let opened_main = main_rect_at(opened_origin, opened);
            assert_eq!(opened_main, closed_main);
            assert_eq!(opened.viewport_size.x, NORMAL_SIZE.x + 2.0 * SHADOW_MARGIN);
            assert_eq!(
                opened.viewport_size.y,
                closed.main_size.y + SETTINGS_SIZE.y + 2.0 * SHADOW_MARGIN
            );
        }
        let normal = Layout::compute(1.0, true);
        assert_eq!(normal.viewport_size, Vec2::new(488.0, 944.0));
        assert_eq!(normal.main_offset, Vec2::new(64.0, 678.0));
        assert_eq!(normal.panel_offset, Vec2::new(64.0, 64.0));
    }

    #[test]
    fn resize_keeps_widget_visible_even_when_only_size_has_arrived() {
        for height in [220.0, 430.0, 614.0] {
            let target = Layout::compute_with_panel_height(1.0, true, height);
            let closed = Layout::compute(1.0, false);
            for size in [closed.viewport_size, target.viewport_size] {
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                for layout in [closed, target] {
                    let origin = pointer_frame::canvas_origin(screen, layout.viewport_size);
                    let main = main_rect_at(origin, layout);
                    assert!(screen.contains_rect(main));
                    assert_eq!(main.bottom(), screen.bottom() - SHADOW_MARGIN);
                }
            }
        }
    }

    #[test]
    fn header_controls_receive_second_click_without_native_motion() {
        for kind in [
            PanelKind::Inventory,
            PanelKind::Ranking,
            PanelKind::Settings,
        ] {
            let ctx = egui::Context::default();
            let mut tracker = pointer_frame::PointerFrame::default();
            let mut clicks = 0;
            let mut point = Pos2::ZERO;
            for step in 0..8 {
                let opened = step >= 4;
                let layout = Layout::compute(1.0, opened);
                let main = main_rect_at(Pos2::ZERO, layout);
                let rect = match kind {
                    PanelKind::Inventory => normal_bag_rect(main, true),
                    PanelKind::Ranking => normal_trophy_rect(main, true),
                    PanelKind::Settings => normal_gear_rect(main, true),
                };
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, layout.viewport_size)),
                    ..Default::default()
                };
                let pos = Pos2::new(0.0, 700.0 - layout.panel_size.y);
                input
                    .viewports
                    .entry(input.viewport_id)
                    .or_default()
                    .inner_rect = Some(Rect::from_min_size(pos, layout.viewport_size));
                if step == 1 {
                    point = rect.center();
                    input.events.push(egui::Event::PointerMoved(point));
                }
                if matches!(step, 2 | 3 | 6 | 7) {
                    input.events.push(egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed: step == 2 || step == 6,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                tracker.reconcile(&mut input, step == 4);
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let mut clicked = false;
                        if kind == PanelKind::Settings {
                            show_gear(ui, rect, 0.0, opened, false, &mut clicked);
                        } else {
                            clicked =
                                widget_view::show_absolute_control(ui, rect, kind, opened, "");
                        }
                        clicks += usize::from(clicked);
                    });
                });
            }
            assert_eq!(clicks, 2, "{kind:?}");
        }
    }

    #[test]
    fn hidden_diagnostic_control_cannot_intercept_the_widget() {
        let ctx = egui::Context::default();
        let body = Rect::from_min_size(Pos2::new(30.0, 30.0), Vec2::new(290.0, 80.0));
        let hidden = body.translate(Vec2::new(0.0, 130.0));
        let mut widget_clicks = 0;
        for step in 0..4 {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(hidden.center()));
            if step >= 2 {
                input.events.push(egui::Event::PointerButton {
                    pos: hidden.center(),
                    button: egui::PointerButton::Primary,
                    pressed: step == 2,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let response = ui.interact(hidden, Id::new("widget"), Sense::click());
                    widget_clicks += usize::from(response.clicked());
                    ui.allocate_ui_at_rect(body, |ui| {
                        diagnostic_scroll(ui, body, |ui| {
                            ui.set_min_height(360.0);
                            assert!(!ui.clip_rect().intersects(hidden));
                            let field = ui.put(hidden, egui::Button::new("Masqué"));
                            assert!(!field.clicked());
                            assert!(!field.hovered());
                        });
                    });
                });
            });
        }
        assert_eq!(widget_clicks, 1);
    }

    #[test]
    fn viewport_compensation_expires_if_native_command_is_ignored() {
        assert!(!viewport_command_timed_out(None, 10.0));
        assert!(!viewport_command_timed_out(Some(10.0), 10.49));
        assert!(viewport_command_timed_out(Some(10.0), 10.5));
    }

    #[test]
    fn viewport_command_lag_does_not_move_the_counter() {
        let closed = Layout::compute(1.0, false);
        let opened = Layout::compute(1.0, true);
        let closed_origin = Pos2::new(500.0, 798.0);
        let closed_main = main_rect_at(closed_origin, closed);
        let anchor = MainAnchor {
            center_x: closed_main.center().x,
            bottom_y: closed_main.bottom(),
        };
        let opened_origin = viewport_origin(anchor, opened);

        let opening = transition_origin(opened_origin, closed_origin);
        assert_eq!(opening, Pos2::new(0.0, -SETTINGS_SIZE.y));
        let during_open = main_rect_at(closed_origin + Vec2::new(opening.x, opening.y), opened);
        assert_eq!(during_open, closed_main);

        let closing = transition_origin(closed_origin, opened_origin);
        assert_eq!(closing, Pos2::new(0.0, SETTINGS_SIZE.y));
        let during_close = main_rect_at(opened_origin + Vec2::new(closing.x, closing.y), closed);
        assert_eq!(during_close, closed_main);
        assert_eq!(transition_origin(opened_origin, opened_origin), Pos2::ZERO);
    }

    #[test]
    fn reset_layout_extends_the_panel_without_moving_the_counter() {
        for (mode_animation, expected_viewport) in [
            (1.0, Vec2::new(488.0, 1082.0)),
            (0.0, Vec2::new(488.0, 960.0)),
        ] {
            let opened = Layout::compute(mode_animation, true);
            let confirming = Layout::compute_with_reset(mode_animation, true, 1.0);
            let origin = Pos2::new(500.0, 100.0);
            let opened_main = main_rect_at(origin, opened);
            let anchor = MainAnchor {
                center_x: opened_main.center().x,
                bottom_y: opened_main.bottom(),
            };
            let confirming_origin = viewport_origin(anchor, confirming);
            assert_eq!(main_rect_at(confirming_origin, confirming), opened_main);
            assert_eq!(confirming.panel_size, SETTINGS_CONFIRM_SIZE);
            assert_eq!(confirming.viewport_size, expected_viewport);
        }
    }

    #[test]
    fn compact_panel_overflows_fifty_five_pixels_on_each_side() {
        let layout = Layout::compute(0.0, true);
        assert_eq!(layout.viewport_size, Vec2::new(488.0, 822.0));
        assert_eq!(layout.main_offset, Vec2::new(119.0, 678.0));
        assert_eq!(layout.panel_offset, Vec2::splat(SHADOW_MARGIN));
        assert_eq!(layout.main_offset.x - SHADOW_MARGIN, 55.0);
        assert_eq!(
            layout.viewport_size.x - layout.main_offset.x - layout.main_size.x - SHADOW_MARGIN,
            55.0
        );
    }

    #[test]
    fn totals_use_french_thousands_groups_and_fit() {
        assert_eq!(format_total(0), "0");
        assert_eq!(format_total(12_847), "12\u{202f}847");
        assert_eq!(format_total(123_456_789), "123\u{202f}456\u{202f}789");
        assert_eq!(fit_font_size(100.0, 44.0, |size| size * 2.0), 44.0);
        assert_eq!(fit_font_size(100.0, 44.0, |size| size * 4.0), 25.0);
        assert_eq!(fit_font_size(10.0, 44.0, |size| size * 4.0), 12.0);
        assert_eq!(
            fit_font_size_with_min(10.0, 44.0, 6.0, |size| size * 4.0),
            6.0
        );
    }

    #[test]
    fn total_edit_is_strict_and_covers_the_full_u64_range() {
        assert_eq!(parse_total_edit("0"), Ok(0));
        assert_eq!(parse_total_edit("000500"), Ok(500));
        assert_eq!(parse_total_edit("18446744073709551615"), Ok(u64::MAX));
        for invalid in ["", "-1", "+1", " 1", "1 ", "1.0", "1_000", "１２"] {
            assert!(parse_total_edit(invalid).is_err(), "accepté : {invalid:?}");
        }
        assert!(parse_total_edit("18446744073709551616").is_err());
        assert!(parse_total_edit("999999999999999999999999").is_err());
    }

    #[test]
    fn total_edit_stays_inside_the_validated_settings_panel() {
        let panel = Rect::from_min_size(Pos2::ZERO, SETTINGS_SIZE);
        let layout = total_edit_layout(panel);
        assert_eq!(layout.label_y, 531.0);
        assert_eq!(layout.input.min, Pos2::new(19.0, 550.0));
        assert_eq!(layout.input.size(), Vec2::new(210.0, 34.0));
        assert_eq!(layout.apply.min, Pos2::new(237.0, 550.0));
        assert_eq!(layout.apply.size(), Vec2::new(104.0, 34.0));
        assert_eq!(
            layout.message,
            Rect::from_min_size(Pos2::new(19.0, 590.0), Vec2::new(322.0, 16.0))
        );
        assert!(layout.input.bottom() <= layout.message.top());
        assert!(layout.message.bottom() <= panel.bottom() - 8.0);
    }

    #[test]
    fn reset_tray_matches_the_validated_mockup_and_clips_closed() {
        let closed_panel = Rect::from_min_size(Pos2::ZERO, SETTINGS_SIZE);
        let closed = reset_tray_layout(closed_panel, 0.0);
        assert!(closed.tray.top() >= closed_panel.bottom());
        for step in 0..=20 {
            let animation = step as f32 / 20.0;
            let panel = Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(
                    SETTINGS_SIZE.x,
                    lerp(SETTINGS_SIZE.y, SETTINGS_CONFIRM_SIZE.y, animation),
                ),
            );
            let layout = reset_tray_layout(panel, animation);
            let visible = layout.tray.intersect(layout.viewport);
            if visible.is_positive() {
                assert!(
                    visible.top() >= SETTINGS_CONFIRM_SIZE.y - RESET_TRAY_HEIGHT - 0.001,
                    "le tiroir approche trop de open here à animation={animation}"
                );
            }
        }

        let panel = Rect::from_min_size(Pos2::ZERO, SETTINGS_CONFIRM_SIZE);
        let layout = reset_tray_layout(panel, 1.0);
        // Le tiroir remonte de 102 px sans recouvrir open here, la croix ou la roue.
        assert_eq!(
            layout.viewport.min.y,
            SETTINGS_CONFIRM_SIZE.y - RESET_TRAY_HEIGHT
        );
        assert_eq!(
            layout.tray.top(),
            SETTINGS_CONFIRM_SIZE.y - RESET_TRAY_HEIGHT
        );
        assert_eq!(layout.viewport.min, Pos2::new(0.0, 512.0));
        assert_eq!(layout.viewport.size(), Vec2::new(360.0, 240.0));
        assert_eq!(layout.tray.min, Pos2::new(19.0, 512.0));
        assert_eq!(layout.tray.size(), Vec2::new(322.0, 240.0));
        assert_eq!(layout.message.min, Pos2::new(27.0, 519.0));
        assert_eq!(layout.message.size(), Vec2::new(306.0, 13.0));
        assert_eq!(layout.display.min, Pos2::new(27.0, 535.0));
        assert_eq!(layout.display.size(), Vec2::new(306.0, 45.0));
        assert_eq!(layout.keypad.min, Pos2::new(27.0, 587.0));
        assert_eq!(layout.keypad.size(), Vec2::new(206.0, 154.0));
        assert_eq!(layout.confirm.min, Pos2::new(243.0, 587.0));
        assert_eq!(layout.confirm.size(), Vec2::new(90.0, 154.0));
        for index in 0..11 {
            let key = reset_key_rect(&layout, index);
            assert!(key.left() >= layout.keypad.left() - 0.001);
            assert!(key.right() <= layout.keypad.right() + 0.001);
            assert!(key.top() >= layout.keypad.top() - 0.001);
            assert!(key.bottom() <= layout.keypad.bottom() + 0.001);
        }
        let zero = reset_key_rect(&layout, 9);
        let backspace = reset_key_rect(&layout, 10);
        assert!((zero.width() - 135.333_33).abs() < 0.001);
        assert!((zero.right() + 6.0 - backspace.left()).abs() < 0.001);
        assert!((backspace.right() - layout.keypad.right()).abs() < 0.001);
    }

    #[test]
    fn reset_display_compresses_from_six_to_twenty_digits() {
        for length in 0..=RESET_MAX_DIGITS {
            let (count, gap, scale) = reset_display_metrics(length);
            assert_eq!(count, 6_usize.max(length));
            assert!(scale > 0.0 && scale <= 1.0);
            let width = count as f32 * 28.0 * scale + (count - 1) as f32 * gap;
            assert!(width <= 286.001, "longueur {length}, largeur {width}");
        }
        let (count, gap, scale) = reset_display_metrics(RESET_MAX_DIGITS);
        assert_eq!(count, 20);
        assert_eq!(gap, 2.0);
        assert!((scale - 248.0 / 560.0).abs() < 0.0001);
        assert_eq!(
            sanitize_confirmation_value("123456789012345678901234"),
            "12345678901234567890"
        );
    }

    #[test]
    fn reset_confirmation_requires_the_exact_current_total() {
        assert_eq!(sanitize_confirmation_value("12a-3 4"), "1234");
        assert!(confirmation_matches("12345", 12_345));
        assert!(confirmation_matches("00123", 123));
        assert!(confirmation_matches("18446744073709551615", u64::MAX));
        assert!(!confirmation_matches("", 0));
        assert!(!confirmation_matches("123", 124));
        assert!(!confirmation_matches("18446744073709551616", u64::MAX));
        assert!(!confirmation_matches("12x", 12));
    }

    #[test]
    fn reset_keyboard_has_eleven_non_overlapping_keys_and_a_full_height_confirm() {
        let panel = Rect::from_min_size(Pos2::ZERO, SETTINGS_CONFIRM_SIZE);
        let layout = reset_tray_layout(panel, 1.0);
        let keys = (0..11)
            .map(|index| reset_key_rect(&layout, index))
            .collect::<Vec<_>>();

        assert_eq!(keys.len(), 11);
        for (index, key) in keys.iter().enumerate() {
            for previous in &keys[..index] {
                assert!(
                    !key.intersect(*previous).is_positive(),
                    "chevauchement entre les touches {index} et une touche précédente"
                );
            }
        }
        assert!((keys[9].width() - (keys[0].width() * 2.0 + 6.0)).abs() < 0.001);
        assert_eq!(layout.confirm.size(), Vec2::new(90.0, 154.0));
        assert_eq!(layout.confirm.min.y, layout.keypad.min.y);
        assert_eq!(layout.confirm.max.y, layout.keypad.max.y);
        assert!(layout.confirm.left() > layout.keypad.right());
    }

    #[test]
    fn captured_click_updates_the_live_total_used_by_confirmation() {
        let shared = shared_v2(504);
        let ignore = std::sync::atomic::AtomicBool::new(false);
        let recorded = crate::capture::record_click(&shared, &ignore)
            .unwrap()
            .unwrap();
        assert_eq!(recorded.value.virtual_clicks, 505);

        let current_total = shared.view().virtual_clicks;
        assert!(!confirmation_matches("504", current_total));
        assert!(confirmation_matches("505", current_total));
        assert_eq!(shared.view().virtual_clicks, 505);
    }

    #[test]
    fn reset_orders_capture_before_read_between_read_and_begin_and_after_begin() {
        let ignore = std::sync::atomic::AtomicBool::new(false);

        // 1. Le clic capturé avant la lecture est inclus dans le total comparé.
        let before_read = shared_v2(504);
        crate::capture::record_click(&before_read, &ignore)
            .unwrap()
            .unwrap();
        let read_total = before_read.view().virtual_clicks;
        assert_eq!(read_total, 505);
        assert!(confirmation_matches("505", read_total));
        assert!(before_read.begin_reset(read_total, 8).is_ok());
        assert_eq!(before_read.view().virtual_clicks, 0);
        assert_eq!(before_read.view().real, 0);

        // 2. Entre la lecture et begin_reset, une non-correspondance refuse
        // prudemment le Reset au lieu de perdre ou compter deux fois le clic.
        let between = shared_v2(504);
        let read_total = between.view().virtual_clicks;
        assert!(confirmation_matches("504", read_total));
        crate::capture::record_click(&between, &ignore)
            .unwrap()
            .unwrap();
        let epoch = between.view().metadata.epoch;
        assert!(between.begin_reset(read_total, 8).is_err());
        assert_eq!(between.view().metadata.epoch, epoch);
        assert_eq!(between.view().virtual_clicks, 505);
        assert_eq!(between.view().real, 1);

        // 3. Après le point de linéarisation begin_reset, le clic appartient à
        // la nouvelle époque et reste dirty pour la sauvegarde suivante.
        let after_begin = shared_v2(504);
        let preparation = after_begin.begin_reset(504, 8).unwrap().value;
        crate::capture::record_click(&after_begin, &ignore)
            .unwrap()
            .unwrap();
        let completed = after_begin
            .complete_reset(&preparation.ticket, true)
            .unwrap();
        assert_eq!(completed.value, crate::core::v2::ResetCompletion::Persisted);
        assert_eq!(after_begin.view().metadata.epoch, 8);
        assert_eq!(after_begin.view().virtual_clicks, 1);
        assert_eq!(after_begin.view().real, 1);
        assert!(after_begin.view().dirty);
    }

    #[test]
    fn cover_alarm_starts_on_opening_and_stops_on_every_close() {
        assert_eq!(
            cover_alarm_transition(false, true),
            Some(CoverAlarmTransition::Play)
        );
        assert_eq!(cover_alarm_transition(true, true), None);
        assert_eq!(
            cover_alarm_transition(true, false),
            Some(CoverAlarmTransition::Stop)
        );
        assert_eq!(
            cover_alarm_transition(false, false),
            Some(CoverAlarmTransition::Stop)
        );
    }

    #[test]
    fn confirmation_leaves_navigation_available_but_writes_lock_controls() {
        let mut view = SettingsView {
            mode: DisplayMode::Normal,
            always_on_top: false,
            toggle_animation: 0.0,
            tier_sounds: true,
            tier_sounds_animation: 1.0,
            cover_open: true,
            cover_angle: 0.0,
            confirming: true,
            reset_in_flight: false,
            pulse: 0.0,
            native_wayland: false,
            allow_total_edit: true,
            total_edit_in_flight: false,
        };
        assert!(!view.interaction_locked());
        assert!(!view.close_locked());
        assert!(!options_are_locked(false, false));
        assert!(outside_action_cancels_confirmation(true, false, false));
        assert!(!outside_action_cancels_confirmation(false, false, false));

        view.reset_in_flight = true;
        assert!(view.interaction_locked());
        assert!(view.close_locked());
        assert!(options_are_locked(true, false));
        assert!(!outside_action_cancels_confirmation(true, true, false));

        view.reset_in_flight = false;
        view.total_edit_in_flight = true;
        assert!(view.interaction_locked());
        assert!(view.close_locked());
        assert!(options_are_locked(false, true));
        assert!(!outside_action_cancels_confirmation(true, false, true));

        assert!(!options_are_locked(false, false));
    }

    #[test]
    fn normal_drag_covers_available_header_without_covering_controls() {
        let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
        for has_badge in [false, true] {
            for inventory_non_empty in [false, true] {
                let header = normal_header_rect(main, has_badge);
                let rank = normal_rank_rect(main, has_badge);
                let trophy = normal_trophy_rect(main, has_badge);
                let gear = normal_gear_rect(main, has_badge);
                let bag = normal_bag_rect(main, has_badge);
                let drags = normal_drag_rects(main, has_badge, inventory_non_empty);
                assert_eq!(drags.len(), if inventory_non_empty { 2 } else { 1 });
                for drag in &drags {
                    assert_eq!(drag.bottom(), header.bottom());
                    assert!(drag.right() <= rank.left() - 8.0 + 0.001);
                    assert!(!drag.intersect(rank).is_positive());
                    assert!(!drag.intersect(trophy).is_positive());
                    assert!(!drag.intersect(gear).is_positive());
                    if inventory_non_empty {
                        assert!(!drag.intersect(bag).is_positive());
                    }
                    assert!(drag.bottom() < main.bottom());
                }
                let display_only = Rect::from_min_size(
                    Pos2::new(main.left(), header.bottom()),
                    Vec2::new(main.width(), main.height() - header.height()),
                );
                assert!(drags.iter().all(|drag| drag.bottom() <= display_only.top()));
            }
        }
    }

    #[test]
    fn normal_header_orders_logo_bag_flexible_space_rank_trophy_and_gear() {
        let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
        for has_badge in [false, true] {
            let logo = normal_logo_rect(main, has_badge);
            let bag = normal_bag_rect(main, has_badge);
            let rank = normal_rank_rect(main, has_badge);
            let trophy = normal_trophy_rect(main, has_badge);
            let gear = normal_gear_rect(main, has_badge);
            let drags = normal_drag_rects(main, has_badge, true);
            assert!(logo.right() < bag.left());
            assert!(bag.right() < drags[1].left());
            assert!(drags[1].right() < rank.left());
            assert!(rank.right() < trophy.left());
            assert!(trophy.right() < gear.left());
            assert!(gear.right() <= main.right());
        }
    }

    #[test]
    fn always_on_top_is_disabled_by_default() {
        assert_eq!(default_window_level(), WindowLevel::Normal);
    }

    #[test]
    fn always_on_top_maps_to_the_native_window_level() {
        assert_eq!(window_level(true), WindowLevel::AlwaysOnTop);
        assert_eq!(window_level(false), WindowLevel::Normal);
    }

    #[test]
    fn gear_is_selected_only_when_settings_is_the_destination() {
        assert!(!settings_panel_selected(None));
        assert!(settings_panel_selected(Some(PanelKind::Settings)));
        assert!(!settings_panel_selected(Some(PanelKind::Ranking)));
        assert!(!settings_panel_selected(Some(PanelKind::Inventory)));
    }

    #[test]
    fn gear_teeth_are_eight_compact_radial_shapes() {
        assert_eq!(GEAR_TEETH, 8);
        for index in 0..GEAR_TEETH {
            let angle = index as f32 * std::f32::consts::TAU / GEAR_TEETH as f32;
            for point in gear_tooth_points(Pos2::ZERO, 10.0, angle) {
                let radius = (point.x * point.x + point.y * point.y).sqrt();
                assert!((radius - 7.0).abs() < 0.001 || (radius - 10.0).abs() < 0.001);
            }
        }
    }

    #[test]
    fn normal_status_never_covers_the_counter() {
        let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
        let badge = normal_badge_rect(main);
        let counter = normal_badge_counter_rect(main, badge);
        let status = normal_status_rect(main, Some(badge));
        assert_eq!(status, badge);
        assert!(!status.intersect(counter).is_positive());

        let header_height = normal_header_rect(main, false).height();
        let plain_counter = Rect::from_min_size(
            Pos2::new(main.left(), main.top() + header_height),
            Vec2::new(main.width(), 86.0),
        );
        let plain_status = normal_status_rect(main, None);
        assert!(!plain_status.intersect(plain_counter).is_positive());
    }

    #[test]
    fn normal_badge_layout_centers_counter_on_window_and_keeps_name_at_bottom() {
        let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
        let badge = normal_badge_rect(main);
        let counter = normal_badge_counter_rect(main, badge);
        let name = normal_badge_name_rect(main, badge);
        assert_eq!(badge.min, Pos2::new(12.0, 68.0));
        assert_eq!(badge.max, Pos2::new(140.0, 196.0));
        assert_eq!(badge.size(), Vec2::splat(128.0));
        assert_eq!(main.bottom() - badge.bottom(), NORMAL_BADGE_MARGIN_BOTTOM);
        assert_eq!(counter.min, Pos2::new(152.0, 46.0));
        assert_eq!(counter.max, Pos2::new(348.0, 172.0));
        assert!(main.center().y > counter.top());
        assert!(main.center().y < counter.bottom());
        assert!(counter.left() >= badge.right() + NORMAL_BADGE_NAME_GAP);
        assert!(counter.right() <= main.right() - NORMAL_BADGE_MARGIN_X);
        assert!(counter.bottom() <= name.top());
        assert_eq!(name.bottom(), main.bottom() - NORMAL_BADGE_MARGIN_BOTTOM);
        assert_eq!(name.height(), NORMAL_BADGE_NAME_HEIGHT);
        assert_eq!(NORMAL_BADGE_NAME_FONT_SIZE, 14.0);
        assert_eq!(NORMAL_BADGE_NAME_MIN_FONT_SIZE, 9.0);
        assert_eq!(normal_badge_name_preferred_font_size(badge), Some(14.0));
        let tiny_badge = Rect::from_min_size(Pos2::ZERO, Vec2::splat(12.0));
        assert_eq!(normal_badge_name_preferred_font_size(tiny_badge), None);
    }

    #[test]
    fn normal_badge_total_grows_for_short_totals_and_stays_centered() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 320.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
                let badge = normal_badge_rect(main);
                let counter = normal_badge_counter_rect(main, badge);
                let name = normal_badge_name_rect(main, badge);
                let mut previous_font_size = f32::INFINITY;
                for (index, total) in [500, 2_000_000, u64::MAX].into_iter().enumerate() {
                    let formatted = format_total(total);
                    let layout = normal_badge_counter_text_layout(ui, main, counter, &formatted)
                        .expect("layout du compteur Normal");
                    let clicks_size =
                        measure_text(ui, "CLICS", NORMAL_BADGE_CLICS_FONT_SIZE, 900, 0.18);
                    let clicks_painted =
                        egui::Align2::CENTER_CENTER.anchor_size(layout.clicks_center, clicks_size);
                    assert!((layout.total_rect.center().y - main.center().y).abs() < 0.01);
                    assert!(layout.font_size < previous_font_size);
                    if index == 0 {
                        assert!(layout.font_size > 30.0);
                    }
                    previous_font_size = layout.font_size;
                    assert!(layout.total_rect.left() >= counter.left() - 0.01);
                    assert!(layout.total_rect.right() <= counter.right() + 0.01);
                    assert!(layout.total_rect.top() >= counter.top() - 0.01);
                    assert!(layout.total_rect.bottom() <= clicks_painted.top() + 0.01);
                    let clicks_gap = clicks_painted.top() - layout.total_rect.bottom();
                    assert!((clicks_gap - NORMAL_BADGE_COUNTER_SECTION_GAP).abs() < 0.01);
                    assert!(clicks_painted.bottom() <= counter.bottom() + 0.01);
                    assert!(counter.bottom() <= name.top());
                }
            });
        });
    }

    #[test]
    fn every_badge_name_fits_the_small_bottom_strip_with_real_lato_metrics() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 320.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
                let badge_rect = normal_badge_rect(main);
                let name_rect = normal_badge_name_rect(main, badge_rect);
                for badge in crate::core::BADGES.iter() {
                    let font_size = fit_font_size_with_min(
                        name_rect.width(),
                        NORMAL_BADGE_NAME_FONT_SIZE,
                        NORMAL_BADGE_NAME_MIN_FONT_SIZE,
                        |size| measure_text(ui, badge.name, size, 800, -0.02).x,
                    );
                    let measured = measure_text(ui, badge.name, font_size, 800, -0.02);
                    assert!(font_size <= NORMAL_BADGE_NAME_FONT_SIZE);
                    assert!(font_size >= NORMAL_BADGE_NAME_MIN_FONT_SIZE);
                    assert!(
                        measured.x <= name_rect.width() + 0.01,
                        "Nom trop large : {} {measured:?}",
                        badge.name
                    );
                    let painted = egui::Align2::LEFT_BOTTOM
                        .anchor_size(Pos2::new(name_rect.left(), name_rect.bottom()), measured);
                    assert!(painted.top() >= name_rect.top() - 1.0);
                    assert!(painted.bottom() <= name_rect.bottom() + 0.01);
                }
            });
        });
    }

    #[test]
    fn ultra_collector_halos_are_progressive_and_alive() {
        let styles = crate::core::BADGES[11..18]
            .iter()
            .map(|badge| halo_style(badge).expect("halo Ultra Collector"))
            .collect::<Vec<_>>();
        for pair in styles.windows(2) {
            assert!(pair[1].strength > pair[0].strength);
            assert!(pair[1].radius > pair[0].radius);
            assert!(pair[1].border_strength > pair[0].border_strength);
        }
        let ultimate = halo_style(&crate::core::BADGES[18]).expect("halo Ultime");
        assert!(ultimate.strength > styles[6].strength * 2.0);
        assert!(ultimate.radius > styles[6].radius);
        assert!(halo_style(&crate::core::BADGES[0]).is_none());

        let style = styles[0];
        let (first_offset, first_pulse) = halo_motion(style, 0.0);
        let (second_offset, second_pulse) = halo_motion(style, 0.37);
        let delta = first_offset - second_offset;
        assert!(delta.x.abs() + delta.y.abs() > 0.001);
        assert!((first_pulse - second_pulse).abs() > 0.0001);
        for (offset, pulse) in [halo_motion(style, 0.0), halo_motion(style, 0.37)] {
            assert!(offset.x.abs() <= style.drift + 0.001);
            assert!(offset.y.abs() <= style.drift * 0.65 + 0.001);
            assert!((pulse - 1.0).abs() <= style.pulse + 0.001);
        }
    }

    #[test]
    fn maximum_total_fits_every_counter_with_real_lato_metrics() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 320.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let formatted = format_total(u64::MAX);
                let compact = Rect::from_min_size(Pos2::ZERO, COMPACT_SIZE);
                let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
                let badge = normal_badge_rect(main);
                let normal_counter = normal_badge_counter_rect(main, badge);
                for (width, preferred) in [
                    (compact_layout(compact, false).text_rect.width(), 44.0),
                    (compact_layout(compact, true).text_rect.width(), 44.0),
                    (NORMAL_SIZE.x - 50.0, 52.0),
                ] {
                    let font_size = fitted_font_size(ui, &formatted, width, preferred);
                    let measured = measure_text(ui, &formatted, font_size, 900, -0.045);
                    assert!(
                        measured.x <= width + 0.01,
                        "Total maximal trop large : {measured:?} pour {width}px à {font_size}px"
                    );
                }
                let layout = normal_badge_counter_text_layout(ui, main, normal_counter, &formatted)
                    .expect("layout Normal du total maximal");
                let measured = measure_text(ui, &formatted, layout.font_size, 900, -0.045);
                assert!(
                    measured.x <= normal_counter.width() + 0.01,
                    "Total Normal maximal trop large : {measured:?}"
                );
                assert!(layout.total_rect.left() >= normal_counter.left() - 0.01);
                assert!(layout.total_rect.right() <= normal_counter.right() + 0.01);
            });
        });
    }

    #[test]
    fn css_alpha_is_premultiplied_in_gamma_space() {
        assert_eq!(
            alpha(Color32::from_rgb(255, 64, 32), 128).to_array(),
            [128, 32, 16, 128]
        );
        assert_eq!(
            color_from_straight([1.0, 0.5, 0.0, 0.5]).to_array(),
            [128, 64, 0, 128]
        );
    }

    #[test]
    fn css_gradients_interpolate_premultiplied_channels() {
        let first = color_from_straight([1.0, 0.0, 0.0, 0.5]);
        let second = color_from_straight([0.0, 0.0, 1.0, 1.0]);
        let mixed = straight_rgba(mix_css(first, second, 0.5));
        assert!((mixed[0] - 1.0 / 3.0).abs() < 0.01);
        assert!(mixed[1].abs() < 0.01);
        assert!((mixed[2] - 2.0 / 3.0).abs() < 0.01);
        assert!((mixed[3] - 0.75).abs() < 0.01);
    }

    #[test]
    fn css_source_over_preserves_premultiplied_alpha() {
        let front = color_from_straight([1.0, 0.0, 0.0, 0.5]);
        let back = color_from_straight([0.0, 0.0, 1.0, 0.5]);
        let composed = premultiplied_rgba(over(front, back));
        assert!((composed[0] - 0.5).abs() < 0.01);
        assert!(composed[1].abs() < 0.01);
        assert!((composed[2] - 0.25).abs() < 0.01);
        assert!((composed[3] - 0.75).abs() < 0.01);
    }
}

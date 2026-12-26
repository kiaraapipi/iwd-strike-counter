use crate::{
    audio::SoundBoard,
    badges::BadgeTextures,
    capture::CaptureHandle,
    core::{badge_for_total, badge_index_for_total, Badge, BadgeRarity, SharedState, BADGES},
    fonts::font,
    message::{AppEvent, SaveCommand},
    rendering::{self, GlassRenderer},
    saver::SaverHandle,
};
use eframe::egui::viewport::WindowLevel;
use eframe::egui::{
    self, Color32, CursorIcon, Id, Pos2, Rect, Rounding, Sense, Stroke, Vec2, ViewportCommand,
};
use eframe::egui_glow::{self, glow};
use std::sync::{
    mpsc::{Receiver, Sender, TryRecvError},
    Arc, Mutex, MutexGuard,
};
use std::time::Duration;

pub const NORMAL_SIZE: Vec2 = Vec2::new(360.0, 202.0);
pub const COMPACT_SIZE: Vec2 = Vec2::new(250.0, 80.0);
pub const SETTINGS_SIZE: Vec2 = Vec2::new(360.0, 614.0);
pub const SETTINGS_CONFIRM_SIZE: Vec2 = Vec2::new(360.0, 854.0);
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
const COMPACT_TEXT_WIDTH: f32 = COMPACT_SIZE.x
    - 2.0
    - COMPACT_PADDING_LEFT
    - COMPACT_PADDING_RIGHT
    - COMPACT_CONTENT_GAP
    - GEAR_SIZE;
const COMPACT_BADGE_TEXT_WIDTH: f32 = COMPACT_SIZE.x
    - 2.0
    - 2.0 * COMPACT_BADGE_PADDING
    - COMPACT_BADGE_SIZE
    - GEAR_SIZE
    - 2.0 * COMPACT_BADGE_GAP;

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
        let mode_animation = mode_animation.clamp(0.0, 1.0);
        let reset_animation = reset_animation.clamp(0.0, 1.0);
        let main_size = Vec2::new(
            lerp(COMPACT_SIZE.x, NORMAL_SIZE.x, mode_animation),
            lerp(COMPACT_SIZE.y, NORMAL_SIZE.y, mode_animation),
        );
        let panel_size = Vec2::new(
            SETTINGS_SIZE.x,
            lerp(SETTINGS_SIZE.y, SETTINGS_CONFIRM_SIZE.y, reset_animation),
        );
        let panel_height = if panel_present { panel_size.y } else { 0.0 };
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
            panel_size: Vec2::new(panel_size.x, panel_height),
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
    }
}

fn badge_animation_key(total: u64) -> usize {
    badge_index_for_total(total).map_or(0, |index| index + 1)
}

#[derive(Clone, Copy)]
struct MainView<'a> {
    total: u64,
    status: Option<&'a str>,
    badge_textures: &'a BadgeTextures,
    compact: bool,
    options_animation: f32,
    options_locked: bool,
    badge_animation: f32,
    now: f64,
    native_wayland: bool,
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

impl SettingsView {
    fn interaction_locked(&self) -> bool {
        self.confirming || self.total_edit_in_flight
    }

    fn close_locked(&self) -> bool {
        self.reset_in_flight || self.total_edit_in_flight
    }

    fn cover_locked(&self) -> bool {
        self.reset_in_flight || self.total_edit_in_flight
    }
}

fn options_are_locked(
    confirming: bool,
    reset_in_flight: bool,
    total_edit_in_flight: bool,
    reset_tray_animation: f32,
) -> bool {
    reset_in_flight || total_edit_in_flight || (!confirming && reset_tray_animation > 0.001)
}

struct TotalEditView<'a> {
    value: &'a mut String,
    error: Option<&'a str>,
    notice: Option<&'a str>,
    in_flight: bool,
}

pub struct ClickerApp {
    shared: Arc<Mutex<SharedState>>,
    events: Receiver<AppEvent>,
    command_tx: Sender<SaveCommand>,
    _saver: SaverHandle,
    capture: Option<CaptureHandle>,
    total: u64,
    badge_key: usize,
    rendered_badge_key: usize,
    badge_started_at: Option<f64>,
    badge_textures: BadgeTextures,
    audio: SoundBoard,
    capture_error: Option<String>,
    confirming: bool,
    reset_in_flight: bool,
    confirmation_value: String,
    confirmation_error: Option<String>,
    cover_open: bool,
    positioned: bool,
    viewport_configured: bool,
    native_wayland: bool,
    show_options: bool,
    mode: DisplayMode,
    always_on_top: bool,
    applied_layout: Option<Layout>,
    main_anchor: Option<MainAnchor>,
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
}

impl ClickerApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        shared: Arc<Mutex<SharedState>>,
        events: Receiver<AppEvent>,
        saver: SaverHandle,
        capture: Option<CaptureHandle>,
        startup_warning: Option<String>,
        native_wayland: bool,
        renderer: Arc<Mutex<GlassRenderer>>,
        badge_textures: BadgeTextures,
        allow_total_edit: bool,
    ) -> Self {
        let command_tx = saver.sender();
        let total = lock_shared(&shared).counter.total();
        let active_badge = badge_animation_key(total);
        let capture_error = capture.as_ref().and_then(|capture| {
            let status = capture.status();
            if status.errors.is_empty() {
                None
            } else {
                Some(format!(
                    "{} [{} périphérique(s) capturé(s)]",
                    status.errors.join(" ; "),
                    status.devices.len()
                ))
            }
        });
        Self {
            shared,
            events,
            command_tx,
            _saver: saver,
            capture,
            total,
            badge_key: active_badge,
            rendered_badge_key: usize::MAX,
            badge_started_at: None,
            badge_textures,
            audio: SoundBoard::new(),
            capture_error,
            confirming: false,
            reset_in_flight: false,
            confirmation_value: String::new(),
            confirmation_error: None,
            cover_open: false,
            positioned: false,
            viewport_configured: false,
            native_wayland,
            show_options: false,
            mode: DisplayMode::Normal,
            always_on_top: DEFAULT_ALWAYS_ON_TOP,
            applied_layout: None,
            main_anchor: None,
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
        }
    }

    fn clear_reset_flow(&mut self) {
        self.audio.stop_alarm();
        self.cover_open = false;
        self.confirming = false;
        self.reset_in_flight = false;
        // Conserver la saisie pendant la rentrée du tiroir évite un clignotement.
        // enter_confirmation la réinitialise avant chaque nouvelle tentative.
    }

    fn close_options(&mut self) {
        self.clear_reset_flow();
        self.show_options = false;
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
            || !self.show_options
            || self.confirming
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

    fn enter_confirmation(&mut self) {
        if !self.cover_open || self.confirming || self.total_edit_in_flight {
            return;
        }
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
        let current_total = lock_shared(&self.shared).counter.total();
        if !confirmation_matches(&self.confirmation_value, current_total) {
            self.confirmation_error =
                Some("Valeur incorrecte. Utilise BACKSPACE ou referme le couvercle.".into());
            return;
        }
        self.reset_in_flight = true;
        self.confirmation_error = None;
        if let Err(error) = self.command_tx.send(SaveCommand::Reset) {
            self.reset_in_flight = false;
            self.confirmation_error = Some(format!("Reset impossible : {error}"));
        }
    }

    fn sync_total_from_shared(&mut self) {
        let total = lock_shared(&self.shared).counter.total();
        self.total = total;
        self.badge_key = badge_animation_key(total);
    }

    fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::ClickRecorded { epoch, outcome } => {
                let current_epoch = lock_shared(&self.shared).epoch;
                if current_epoch == epoch {
                    if let Some(index) = outcome.unlocked_badge {
                        self.audio.play_tier(BADGES[index].rarity);
                    }
                }
            }
            AppEvent::CounterFailed(error) => self.status = Some(error),
            AppEvent::CaptureStopped(error) => self.capture_error = Some(error),
            AppEvent::SaveFailed(error) => self.status = Some(error),
            AppEvent::ResetFinished(result) => {
                self.reset_in_flight = false;
                match result {
                    Ok(warning) => {
                        self.sync_total_from_shared();
                        self.warning = warning;
                        self.status = None;
                        // close_options() interrompt l'alarme dès que le Reset est terminé.
                        self.close_options();
                    }
                    Err(error) => {
                        self.confirmation_error = Some(format!("Reset impossible : {error}"));
                    }
                }
            }
            AppEvent::TotalSetFinished(result) => {
                self.total_edit_in_flight = false;
                match result {
                    Ok(()) => {
                        self.sync_total_from_shared();
                        self.total_edit_value = self.total.to_string();
                        self.total_edit_error = None;
                        self.total_edit_notice =
                            Some("Total appliqué et sauvegardé dans le dossier de test.".into());
                        self.status = None;
                    }
                    Err(error) => {
                        self.total_edit_error = Some(format!("Sauvegarde impossible : {error}"));
                        self.total_edit_notice = None;
                    }
                }
            }
        }
    }

    fn drain_events(&mut self) {
        loop {
            match self.events.try_recv() {
                Ok(event) => self.handle_event(event),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.status = Some("Le canal d’événements est fermé.".into());
                    break;
                }
            }
        }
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
        let main = main_rect_at(rect.min, layout);
        self.main_anchor = Some(MainAnchor {
            center_x: main.center().x,
            bottom_y: main.bottom(),
        });
    }

    fn sync_viewport(&mut self, ctx: &egui::Context, layout: Layout) {
        let previous = self.applied_layout;
        if previous.map(|value| value.viewport_size) != Some(layout.viewport_size) {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(layout.viewport_size));
        }
        if !self.native_wayland && previous != Some(layout) {
            if let Some(anchor) = self.main_anchor {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(viewport_origin(
                    anchor, layout,
                )));
            }
        }
        self.applied_layout = Some(layout);
    }

    fn apply_actions(&mut self, ctx: &egui::Context, actions: InterfaceActions) {
        if actions.start_drag && !self.native_wayland {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if actions.toggle_options && !self.total_edit_in_flight && !self.reset_in_flight {
            if self.show_options {
                // La roue ferme aussi les Paramètres pendant la confirmation.
                self.close_options();
            } else if !self.confirming {
                self.clear_reset_flow();
                self.show_options = true;
                if self.allow_total_edit {
                    // Instantané du total vivant à l'ouverture. La capture native
                    // reste active, y compris dans le mode admin et pendant Reset.
                    self.sync_total_from_shared();
                    self.total_edit_value = self.total.to_string();
                    self.total_edit_error = None;
                    self.total_edit_notice = None;
                }
            }
        }
        if actions.close_options && !self.total_edit_in_flight && !self.reset_in_flight {
            self.close_options();
        }
        if let Some(mode) = actions.mode {
            if mode != self.mode && !self.total_edit_in_flight && !self.confirming {
                self.clear_reset_flow();
                self.mode = mode;
            }
        }
        if let Some(always_on_top) = actions.always_on_top {
            if !self.total_edit_in_flight && !self.confirming {
                self.always_on_top = always_on_top;
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(window_level(always_on_top)));
            }
        }
        if let Some(enabled) = actions.tier_sounds {
            if !self.total_edit_in_flight {
                self.audio.set_tier_enabled(enabled);
            }
        }
        if actions.toggle_cover
            && !self.confirming
            && !self.reset_in_flight
            && !self.total_edit_in_flight
        {
            self.cover_open = !self.cover_open;
            if self.cover_open {
                self.audio.start_alarm();
            } else {
                self.audio.stop_alarm();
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
        reset_tray_animation: f32,
        cover_linear: f32,
        toggle_animation: f32,
        tier_sounds_animation: f32,
        badge_animation: f32,
        now: f64,
    ) {
        let origin = Pos2::ZERO;
        let main_rect = main_rect_at(origin, layout);
        let panel_rect = panel_rect_at(origin, layout, options_animation);
        let status = self
            .status
            .clone()
            .or_else(|| self.warning.clone())
            .or_else(|| self.capture_error.clone());
        let main_view = MainView {
            total: self.total,
            status: status.as_deref(),
            badge_textures: &self.badge_textures,
            compact: self.mode == DisplayMode::Compact,
            options_animation,
            options_locked: options_are_locked(
                self.confirming,
                self.reset_in_flight,
                self.total_edit_in_flight,
                reset_tray_animation,
            ),
            badge_animation,
            now,
            native_wayland: self.native_wayland,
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

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                ui.set_clip_rect(Rect::from_min_size(origin, layout.viewport_size));
                if layout.panel_present {
                    let settings_actions = ui
                        .scope(|ui| {
                            ui.set_opacity(options_animation.clamp(0.0, 1.0));
                            show_settings_ui(ui, panel_rect, settings_view, &self.renderer)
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
                                ui.set_opacity(options_animation.clamp(0.0, 1.0));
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
                let main_actions = show_main_ui(ui, main_rect, main_view);
                actions.merge(main_actions);
                if reset_tray_animation > 0.0 {
                    let confirmation_actions = ui
                        .scope(|ui| {
                            let clip_rect = ui.clip_rect().intersect(panel_rect);
                            ui.set_clip_rect(clip_rect);
                            ui.set_opacity(reset_tray_animation.clamp(0.0, 1.0));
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
        let filtered_value = sanitize_confirmation_value(&confirmation_value);
        if filtered_value != self.confirmation_value {
            self.confirmation_error = None;
        }
        self.confirmation_value = filtered_value;
        self.apply_actions(ctx, actions);
    }
}

impl eframe::App for ClickerApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
        self.sync_total_from_shared();
        self.configure_viewport_once(ctx);
        self.position_once(ctx);

        let options_target = self.show_options;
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
        let panel_present = options_target || options_linear > 0.0;
        let layout =
            Layout::compute_with_reset(mode_animation, panel_present, reset_tray_animation);
        self.sync_viewport(ctx, layout);

        let now = ctx.input(|input| input.time);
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
            reset_tray_animation,
            cover_linear,
            toggle_animation,
            tier_sounds_animation,
            badge_animation,
            now,
        );

        let options_settled = options_linear == if options_target { 1.0 } else { 0.0 };
        let reset_settled = reset_tray_linear == if reset_target { 1.0 } else { 0.0 };
        let mode_settled = mode_linear == if mode_target { 1.0 } else { 0.0 };
        if options_settled && reset_settled && mode_settled {
            self.main_anchor = None;
        }

        let badge_animating = self
            .badge_started_at
            .is_some_and(|started| now - started < BADGE_ANIMATION_SECONDS);
        let beacon_animating = self.cover_open;
        let fast_animation = !options_settled
            || !reset_settled
            || !mode_settled
            || (0.0..1.0).contains(&cover_linear)
            || (0.0..1.0).contains(&toggle_animation)
            || (0.0..1.0).contains(&tier_sounds_linear)
            || badge_animating
            || beacon_animating;
        let halo_animating =
            badge_for_total(self.total).is_some_and(|badge| badge.rarity != BadgeRarity::Classic);
        if fast_animation {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if halo_animating {
            // Environ 30 images/s pour une lumière vivante, sans solliciter
            // le GPU en continu pour les badges Classiques.
            ctx.request_repaint_after(Duration::from_millis(33));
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

    let drag_rect = if compact {
        Rect::from_min_size(
            main_rect.min,
            Vec2::new(
                (main_rect.width() - GEAR_SIZE - 12.0).max(0.0),
                main_rect.height(),
            ),
        )
    } else {
        normal_drag_rect(main_rect, badge_for_total(view.total).is_some())
    };
    let drag_sense = if view.native_wayland {
        Sense::hover()
    } else {
        Sense::drag()
    };
    let drag_response = ui.interact(drag_rect, Id::new("v03_main_drag"), drag_sense);
    if drag_response.hovered() && !view.native_wayland {
        ui.ctx()
            .output_mut(|output| output.cursor_icon = CursorIcon::Grab);
    }
    actions.start_drag = drag_response.drag_started() && !view.native_wayland;

    if compact {
        show_compact_counter(ui, main_rect, rounding, view, &mut actions);
    } else {
        show_normal_counter(ui, main_rect, rounding, view, &mut actions);
    }
    actions
}

fn show_compact_counter(
    ui: &mut egui::Ui,
    main_rect: Rect,
    rounding: Rounding,
    view: MainView<'_>,
    actions: &mut InterfaceActions,
) {
    let badge_index = badge_index_for_total(view.total);
    let badge = badge_for_total(view.total);
    let badge_rect = badge.map(|_| {
        Rect::from_center_size(
            Pos2::new(
                main_rect.left() + 1.0 + COMPACT_BADGE_PADDING + COMPACT_BADGE_SIZE * 0.5,
                main_rect.center().y,
            ),
            Vec2::splat(COMPACT_BADGE_SIZE),
        )
    });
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

    let gear_padding = if badge.is_some() {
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
    let content_gap = if badge.is_some() {
        COMPACT_BADGE_GAP
    } else {
        COMPACT_CONTENT_GAP
    };
    let text_right = gear_rect.left() - content_gap;
    let text_left = badge_rect.map_or(main_rect.left() + 1.0 + COMPACT_PADDING_LEFT, |rect| {
        rect.right() + content_gap
    });
    let text_rect = Rect::from_min_max(
        Pos2::new(text_left, main_rect.top()),
        Pos2::new(text_right, main_rect.bottom()),
    );
    let formatted = format_total(view.total);
    let available_width = if badge.is_some() {
        COMPACT_BADGE_TEXT_WIDTH
    } else {
        COMPACT_TEXT_WIDTH
    };
    let font_size = fitted_font_size(ui, &formatted, available_width, 44.0);

    if let (Some(index), Some(rect)) = (badge_index, badge_rect) {
        paint_badge(
            ui,
            rect,
            view.badge_textures.get(index, true),
            view.badge_animation,
        );
    }
    paint_fitted_total(ui, text_rect, &formatted, font_size);
    if let Some(message) = view.status {
        ui.interact(text_rect, Id::new("v03_compact_status"), Sense::hover())
            .on_hover_text(message);
    }
    show_gear(
        ui,
        gear_rect,
        view.options_animation,
        view.options_locked,
        &mut actions.toggle_options,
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

fn normal_drag_rect(main_rect: Rect, has_badge: bool) -> Rect {
    let header_rect = normal_header_rect(main_rect, has_badge);
    let gear_rect = normal_gear_rect(main_rect, has_badge);
    // Toute la bande haute est prenable, sauf la roue et sa petite marge.
    // La zone d'affichage sous le seuil ne lance jamais de glissement.
    Rect::from_min_max(
        header_rect.min,
        Pos2::new(
            (gear_rect.left() - 8.0).max(header_rect.left()),
            header_rect.bottom(),
        ),
    )
}

fn show_normal_counter(
    ui: &mut egui::Ui,
    main_rect: Rect,
    rounding: Rounding,
    view: MainView<'_>,
    actions: &mut InterfaceActions,
) {
    let badge_index = badge_index_for_total(view.total);
    let badge = badge_for_total(view.total);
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
        view.options_animation,
        view.options_locked,
        &mut actions.toggle_options,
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
        let status_rect = if has_badge {
            Rect::from_min_size(
                Pos2::new(
                    main_rect.left() + NORMAL_BADGE_MARGIN_X,
                    main_rect.top() + NORMAL_BADGE_TOP_OFFSET,
                ),
                Vec2::new(
                    (main_rect.width() - 2.0 * NORMAL_BADGE_MARGIN_X).max(0.0),
                    NORMAL_BADGE_SIZE,
                ),
            )
        } else {
            Rect::from_min_size(
                Pos2::new(main_rect.left() + 16.0, main_rect.top() + 130.0),
                Vec2::new((main_rect.width() - 32.0).max(0.0), 60.0),
            )
        };
        ui.painter().rect(
            status_rect,
            Rounding::same(12.0),
            INK,
            Stroke::new(1.0_f32, BORDER),
        );
        ui.painter().text(
            status_rect.center(),
            egui::Align2::CENTER_CENTER,
            shorten(message, 58),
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

fn show_gear(
    ui: &mut egui::Ui,
    rect: Rect,
    options_animation: f32,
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
    let open = options_animation > 0.001;
    let fill = if open {
        alpha(PINK, 0x28)
    } else {
        alpha(Color32::from_rgb(34, 48, 77), 0xcc)
    };
    let foreground = if open { PINK_LIGHT } else { HAIR };
    let border = if open { PINK_LIGHT } else { alpha(HAIR, 0x55) };
    let angle = options_animation * GEAR_OPEN_ANGLE_DEGREES * std::f32::consts::PI / 180.0;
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
    let rounding = Rounding {
        nw: 20.0,
        ne: 20.0,
        sw: 0.0,
        se: 0.0,
    };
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
    ui.set_clip_rect(panel_rect);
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

    let drag_rect = Rect::from_min_max(
        header_rect.min,
        Pos2::new(close_rect.left() - 8.0, header_rect.bottom()),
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
        Pos2::new(body_x, header_rect.bottom() + 16.0),
        Vec2::new(body_width, 42.0),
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

    let mode_label_y = always_rect.bottom() + 12.0;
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
        Vec2::new(body_width, 48.0),
    );
    show_mode_switch(ui, mode_rect, view, &mut actions);

    let tier_sounds_rect = Rect::from_min_size(
        Pos2::new(body_x, mode_rect.bottom() + 12.0),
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

    let separator_y = tier_sounds_rect.bottom() + 12.0;
    ui.painter().line_segment(
        [
            Pos2::new(body_x, separator_y),
            Pos2::new(body_x + body_width, separator_y),
        ],
        Stroke::new(1.0_f32, alpha(HAIR, 0x22)),
    );
    let reset_title_y = separator_y + 13.0;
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
        "Referme le couvercle ou les Paramètres pour annuler."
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
        view,
        renderer,
        &mut actions,
    );
    actions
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
    ui.set_clip_rect(panel_rect);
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

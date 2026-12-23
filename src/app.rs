use crate::{
    audio::{AudioPlayer, DisabledAudio},
    capture::CaptureHandle,
    core::{visual_index, visual_name, SharedState, VISUAL_NAMES},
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
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, TryRecvError},
    Arc, Mutex, MutexGuard,
};
use std::time::Duration;

pub const NORMAL_SIZE: Vec2 = Vec2::new(360.0, 202.0);
pub const COMPACT_SIZE: Vec2 = Vec2::new(250.0, 80.0);
pub const SETTINGS_SIZE: Vec2 = Vec2::new(360.0, 560.0);
pub const SCREEN_MARGIN: f32 = 16.0;
pub const GEAR_SIZE: f32 = 38.0;
const OPEN_HERE_SIZE: Vec2 = Vec2::new(104.0, 32.0);
const HINGE_SCREW_OFFSETS: [f32; 2] = [9.5, 32.5];
const HINGE_SCREW_CENTER_Y: f32 = 8.5;

const PANEL_ANIMATION_SECONDS: f32 = 0.18;
const MODE_ANIMATION_SECONDS: f32 = 0.18;
const TOGGLE_ANIMATION_SECONDS: f32 = 0.16;
const GRAPHIC_ANIMATION_SECONDS: f64 = 0.36;
const GEAR_OPEN_ANGLE_DEGREES: f32 = 35.0;
const COMPACT_PADDING_LEFT: f32 = 16.0;
const COMPACT_PADDING_RIGHT: f32 = 12.0;
const COMPACT_CONTENT_GAP: f32 = 10.0;
const COMPACT_TEXT_WIDTH: f32 = COMPACT_SIZE.x
    - 2.0
    - COMPACT_PADDING_LEFT
    - COMPACT_PADDING_RIGHT
    - COMPACT_CONTENT_GAP
    - GEAR_SIZE;

const INK: Color32 = Color32::from_rgb(8, 15, 34);
const NAVY: Color32 = Color32::from_rgb(17, 28, 56);
const PANEL: Color32 = Color32::from_rgb(22, 36, 66);
const PANEL_LIGHT: Color32 = Color32::from_rgb(29, 45, 79);
const WHITE: Color32 = Color32::WHITE;
const TEXT: Color32 = Color32::from_rgb(244, 247, 255);
const MUTED: Color32 = Color32::from_rgb(169, 182, 211);
const HAIR: Color32 = Color32::from_rgb(246, 198, 220);
const SKIN: Color32 = Color32::from_rgb(245, 230, 227);
const PINK: Color32 = Color32::from_rgb(240, 46, 145);
const PINK_LIGHT: Color32 = Color32::from_rgb(255, 126, 146);
const BLUE: Color32 = Color32::from_rgb(85, 184, 255);
const RED: Color32 = Color32::from_rgb(200, 40, 60);
const RED_BRIGHT: Color32 = Color32::from_rgb(244, 63, 87);
const METAL: Color32 = Color32::from_rgb(148, 163, 184);
const BORDER: Color32 = Color32::from_rgb(83, 97, 126);
const TOGGLE_OFF: Color32 = Color32::from_rgb(38, 51, 78);
const ERROR: Color32 = Color32::from_rgb(255, 110, 130);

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
    panel_present: bool,
}

impl Layout {
    fn compute(mode_animation: f32, panel_present: bool) -> Self {
        let mode_animation = mode_animation.clamp(0.0, 1.0);
        let main_size = Vec2::new(
            lerp(COMPACT_SIZE.x, NORMAL_SIZE.x, mode_animation),
            lerp(COMPACT_SIZE.y, NORMAL_SIZE.y, mode_animation),
        );
        let panel_height = if panel_present { SETTINGS_SIZE.y } else { 0.0 };
        let viewport_size = Vec2::new(
            if panel_present {
                SETTINGS_SIZE.x.max(main_size.x)
            } else {
                main_size.x
            },
            main_size.y + panel_height,
        );
        let main_offset = Vec2::new((viewport_size.x - main_size.x) * 0.5, panel_height);
        let panel_offset = Vec2::new((viewport_size.x - SETTINGS_SIZE.x) * 0.5, 0.0);
        Self {
            viewport_size,
            main_size,
            main_offset,
            panel_offset,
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
    toggle_cover: bool,
    request_reset: bool,
    cancel_reset: bool,
    confirm_reset: bool,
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
        self.toggle_cover |= other.toggle_cover;
        self.request_reset |= other.request_reset;
        self.cancel_reset |= other.cancel_reset;
        self.confirm_reset |= other.confirm_reset;
    }
}

#[derive(Clone, Copy)]
struct MainView<'a> {
    total: u64,
    status: Option<&'a str>,
    compact: bool,
    options_animation: f32,
    graphic_animation: f32,
    native_wayland: bool,
}

#[derive(Clone, Copy)]
struct SettingsView {
    mode: DisplayMode,
    always_on_top: bool,
    toggle_animation: f32,
    options_animation: f32,
    cover_open: bool,
    cover_angle: f32,
    confirming: bool,
    pulse: f32,
    native_wayland: bool,
}

pub struct ClickerApp {
    shared: Arc<Mutex<SharedState>>,
    events: Receiver<AppEvent>,
    command_tx: Sender<SaveCommand>,
    _saver: SaverHandle,
    capture: Option<CaptureHandle>,
    total: u64,
    visual_index: usize,
    rendered_visual_index: usize,
    graphic_started_at: Option<f64>,
    audio: DisabledAudio,
    capture_error: Option<String>,
    capture_ignore: Arc<AtomicBool>,
    ignore_clicks: bool,
    unsuspend_after_drain: bool,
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
    last_mode: DisplayMode,
    status: Option<String>,
    warning: Option<String>,
    renderer: Arc<Mutex<GlassRenderer>>,
}

impl ClickerApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        shared: Arc<Mutex<SharedState>>,
        events: Receiver<AppEvent>,
        saver: SaverHandle,
        capture: Option<CaptureHandle>,
        capture_ignore: Arc<AtomicBool>,
        startup_warning: Option<String>,
        native_wayland: bool,
        renderer: Arc<Mutex<GlassRenderer>>,
    ) -> Self {
        let command_tx = saver.sender();
        let total = lock_shared(&shared).counter.total();
        let active_visual = visual_index(total);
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
            visual_index: active_visual,
            rendered_visual_index: usize::MAX,
            graphic_started_at: None,
            audio: DisabledAudio,
            capture_error,
            capture_ignore,
            ignore_clicks: false,
            unsuspend_after_drain: false,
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
            always_on_top: true,
            applied_layout: None,
            main_anchor: None,
            last_options_target: false,
            last_mode: DisplayMode::Normal,
            status: None,
            warning: startup_warning,
            renderer,
        }
    }

    fn clear_reset_flow(&mut self) {
        if self.confirming {
            self.unsuspend_after_drain = true;
        }
        self.cover_open = false;
        self.confirming = false;
        self.reset_in_flight = false;
        self.confirmation_value.clear();
        self.confirmation_error = None;
    }

    fn close_options(&mut self) {
        self.clear_reset_flow();
        self.show_options = false;
    }

    fn enter_confirmation(&mut self) {
        if !self.cover_open || self.confirming {
            return;
        }
        self.suspend_capture();
        self.confirming = true;
        self.reset_in_flight = false;
        self.confirmation_value.clear();
        self.confirmation_error = None;
    }

    fn confirm_reset(&mut self) {
        if self.reset_in_flight {
            return;
        }
        if !confirmation_matches(&self.confirmation_value, self.total) {
            self.confirmation_error = Some("Valeur incorrecte. Le compteur n’a pas changé.".into());
            return;
        }
        self.reset_in_flight = true;
        self.confirmation_error = None;
        if let Err(error) = self.command_tx.send(SaveCommand::Reset) {
            self.reset_in_flight = false;
            self.confirmation_error = Some(format!("Reset impossible : {error}"));
        }
    }

    fn suspend_capture(&mut self) {
        self.capture_ignore.store(true, Ordering::SeqCst);
        self.ignore_clicks = true;
        self.unsuspend_after_drain = false;
        // Prendre le verrou après le drapeau attend les captures déjà en cours.
        // Le total affiché et celui exigé pour confirmation sont ainsi figés ensemble.
        self.sync_total_from_shared();
    }

    fn sync_total_from_shared(&mut self) {
        let total = lock_shared(&self.shared).counter.total();
        self.total = total;
        self.visual_index = visual_index(total);
    }

    fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::ClickRecorded { epoch, outcome } => {
                if self.ignore_clicks {
                    return;
                }
                let current_epoch = lock_shared(&self.shared).epoch;
                if current_epoch == epoch {
                    if let Some(milestone) = outcome.milestone {
                        self.audio.play(milestone);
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
                        self.close_options();
                    }
                    Err(error) => {
                        self.confirmation_error = Some(format!("Reset impossible : {error}"));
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
        if self.unsuspend_after_drain {
            self.ignore_clicks = false;
            self.unsuspend_after_drain = false;
            self.capture_ignore.store(false, Ordering::SeqCst);
        }
    }

    fn configure_viewport_once(&mut self, ctx: &egui::Context) {
        if self.viewport_configured {
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(COMPACT_SIZE));
        ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(Vec2::new(
            NORMAL_SIZE.x,
            NORMAL_SIZE.y + SETTINGS_SIZE.y,
        )));
        self.viewport_configured = true;
    }

    fn position_once(&mut self, ctx: &egui::Context) {
        if self.positioned || !self.viewport_configured || self.native_wayland {
            return;
        }
        let monitor_size = ctx.input(|input| input.viewport().monitor_size);
        if let Some(monitor_size) = monitor_size {
            let position = Pos2::new(
                (monitor_size.x - NORMAL_SIZE.x - SCREEN_MARGIN).max(0.0),
                (monitor_size.y - NORMAL_SIZE.y - SCREEN_MARGIN).max(0.0),
            );
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(position));
            self.positioned = true;
        }
    }

    fn capture_main_anchor(&mut self, ctx: &egui::Context) {
        if self.native_wayland {
            return;
        }
        self.main_anchor = viewport_rect(ctx).map(|rect| MainAnchor {
            center_x: rect.center().x,
            bottom_y: rect.bottom(),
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
        if actions.toggle_options {
            if self.show_options {
                self.close_options();
            } else {
                self.clear_reset_flow();
                self.show_options = true;
            }
        }
        if actions.close_options {
            self.close_options();
        }
        if let Some(mode) = actions.mode {
            if mode != self.mode {
                self.clear_reset_flow();
                self.mode = mode;
            }
        }
        if let Some(always_on_top) = actions.always_on_top {
            self.always_on_top = always_on_top;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(window_level(always_on_top)));
        }
        if actions.toggle_cover && !self.confirming {
            self.cover_open = !self.cover_open;
        }
        if actions.request_reset {
            self.enter_confirmation();
            if self.confirming {
                ctx.memory_mut(|memory| {
                    memory.request_focus(Id::new("v03_confirmation_input"));
                });
            }
        }
        if actions.cancel_reset && !self.reset_in_flight {
            self.clear_reset_flow();
        }
        if actions.confirm_reset && !self.reset_in_flight {
            self.confirm_reset();
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn show_interface(
        &mut self,
        ctx: &egui::Context,
        layout: Layout,
        options_animation: f32,
        cover_linear: f32,
        toggle_animation: f32,
        graphic_animation: f32,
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
            compact: self.mode == DisplayMode::Compact,
            options_animation,
            graphic_animation,
            native_wayland: self.native_wayland,
        };
        let pulse = ((now * std::f32::consts::TAU as f64 / 1.15).sin() as f32 + 1.0) * 0.5;
        let settings_view = SettingsView {
            mode: self.mode,
            always_on_top: self.always_on_top,
            toggle_animation,
            options_animation,
            cover_open: self.cover_open,
            cover_angle: rendering::COVER_ANGLE_DEGREES * rendering::cover_ease(cover_linear),
            confirming: self.confirming,
            pulse,
            native_wayland: self.native_wayland,
        };
        let mut confirmation_value = self.confirmation_value.clone();
        let confirmation_error = self.confirmation_error.clone();
        let mut actions = InterfaceActions::default();

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                ui.set_clip_rect(Rect::from_min_size(origin, layout.viewport_size));
                if layout.panel_present {
                    let settings_actions =
                        show_settings_ui(ui, panel_rect, settings_view, &self.renderer);
                    actions.merge(settings_actions);
                }
                let main_actions = show_main_ui(ui, main_rect, main_view);
                actions.merge(main_actions);
                if self.confirming {
                    let confirmation_actions = show_confirmation_ui(
                        ui,
                        panel_rect,
                        &mut confirmation_value,
                        confirmation_error.as_deref(),
                        self.reset_in_flight,
                        &self.renderer,
                    );
                    actions.merge(confirmation_actions);
                }
            });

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
        if !self.ignore_clicks {
            self.sync_total_from_shared();
        }
        self.configure_viewport_once(ctx);
        self.position_once(ctx);

        let options_target = self.show_options;
        if options_target != self.last_options_target || self.mode != self.last_mode {
            self.capture_main_anchor(ctx);
            self.last_options_target = options_target;
            self.last_mode = self.mode;
        }

        let options_linear = ctx.animate_bool_with_time(
            Id::new("v03_options_panel"),
            options_target,
            PANEL_ANIMATION_SECONDS,
        );
        let options_animation = rendering::css_ease(options_linear);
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
        let panel_present = options_target || options_linear > 0.0;
        let layout = Layout::compute(mode_animation, panel_present);
        self.sync_viewport(ctx, layout);

        let now = ctx.input(|input| input.time);
        if self.rendered_visual_index != self.visual_index {
            self.rendered_visual_index = self.visual_index;
            self.graphic_started_at = Some(now);
        }
        let graphic_animation = self
            .graphic_started_at
            .map(|started| {
                ((now - started) as f32 / GRAPHIC_ANIMATION_SECONDS as f32).clamp(0.0, 1.0)
            })
            .unwrap_or(0.0);

        self.show_interface(
            ctx,
            layout,
            options_animation,
            cover_linear,
            toggle_animation,
            graphic_animation,
            now,
        );

        let options_settled = options_linear == if options_target { 1.0 } else { 0.0 };
        let mode_settled = mode_linear == if mode_target { 1.0 } else { 0.0 };
        if options_settled && mode_settled {
            self.main_anchor = None;
        }

        let graphic_animating = self
            .graphic_started_at
            .is_some_and(|started| now - started < GRAPHIC_ANIMATION_SECONDS);
        let beacon_animating = self.cover_open && !self.confirming;
        if !options_settled
            || !mode_settled
            || (0.0..1.0).contains(&cover_linear)
            || (0.0..1.0).contains(&toggle_animation)
            || graphic_animating
            || beacon_animating
        {
            ctx.request_repaint_after(Duration::from_millis(16));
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
        self.capture_ignore.store(true, Ordering::SeqCst);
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
    ui.painter()
        .rect(main_rect, rounding, NAVY, Stroke::new(1.0_f32, border));

    let drag_rect = if compact {
        Rect::from_min_size(
            main_rect.min,
            Vec2::new(
                (main_rect.width() - GEAR_SIZE - 12.0).max(0.0),
                main_rect.height(),
            ),
        )
    } else {
        Rect::from_min_size(main_rect.min, Vec2::new(150.0, 44.0))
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
        show_compact_counter(ui, main_rect, view, &mut actions);
    } else {
        show_normal_counter(ui, main_rect, view, &mut actions);
    }
    actions
}

fn show_compact_counter(
    ui: &mut egui::Ui,
    main_rect: Rect,
    view: MainView<'_>,
    actions: &mut InterfaceActions,
) {
    let gear_rect = Rect::from_center_size(
        Pos2::new(
            main_rect.right() - 1.0 - COMPACT_PADDING_RIGHT - GEAR_SIZE * 0.5,
            main_rect.center().y,
        ),
        Vec2::splat(GEAR_SIZE),
    );
    let text_right = gear_rect.left() - COMPACT_CONTENT_GAP;
    let text_left = main_rect.left() + 1.0 + COMPACT_PADDING_LEFT;
    let text_rect = Rect::from_min_max(
        Pos2::new(text_left, main_rect.top()),
        Pos2::new(text_right, main_rect.bottom()),
    );
    let formatted = format_total(view.total);
    let font_size = fitted_font_size(&formatted, COMPACT_TEXT_WIDTH, 44.0);
    paint_fitted_total(ui, text_rect, &formatted, font_size);
    if let Some(message) = view.status {
        ui.interact(text_rect, Id::new("v03_compact_status"), Sense::hover())
            .on_hover_text(message);
    }
    show_gear(
        ui,
        gear_rect,
        view.options_animation,
        &mut actions.toggle_options,
    );
}

fn show_normal_counter(
    ui: &mut egui::Ui,
    main_rect: Rect,
    view: MainView<'_>,
    actions: &mut InterfaceActions,
) {
    let header_rect = Rect::from_min_size(main_rect.min, Vec2::new(main_rect.width(), 44.0));
    ui.painter().text(
        Pos2::new(header_rect.left() + 16.0, header_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "iWD!",
        egui::FontId::proportional(23.0),
        PINK,
    );
    let gear_rect = Rect::from_center_size(
        Pos2::new(
            header_rect.right() - 16.0 - GEAR_SIZE * 0.5,
            header_rect.center().y,
        ),
        Vec2::splat(GEAR_SIZE),
    );
    show_gear(
        ui,
        gear_rect,
        view.options_animation,
        &mut actions.toggle_options,
    );

    let counter_rect = Rect::from_min_size(
        Pos2::new(main_rect.left(), main_rect.top() + 44.0),
        Vec2::new(main_rect.width(), 86.0),
    );
    let formatted = format_total(view.total);
    let font_size = fitted_font_size(&formatted, main_rect.width() - 50.0, 52.0);
    let total_rect = Rect::from_min_size(
        Pos2::new(counter_rect.left() + 25.0, counter_rect.top() + 4.0),
        Vec2::new(counter_rect.width() - 50.0, 56.0),
    );
    paint_fitted_total(ui, total_rect, &formatted, font_size);
    ui.painter().text(
        Pos2::new(counter_rect.center().x, counter_rect.bottom() - 13.0),
        egui::Align2::CENTER_CENTER,
        "CLICS",
        egui::FontId::proportional(13.0),
        MUTED,
    );

    let graphic_rect = Rect::from_min_size(
        Pos2::new(main_rect.left() + 16.0, main_rect.top() + 130.0),
        Vec2::new(main_rect.width() - 32.0, 60.0),
    );
    if let Some(message) = view.status {
        ui.painter().rect(
            graphic_rect,
            Rounding::same(12.0),
            INK,
            Stroke::new(1.0_f32, BORDER),
        );
        ui.painter().text(
            graphic_rect.center(),
            egui::Align2::CENTER_CENTER,
            shorten(message, 58),
            egui::FontId::proportional(11.0),
            ERROR,
        );
        ui.interact(graphic_rect, Id::new("v03_status"), Sense::hover())
            .on_hover_text(message);
        return;
    }
    paint_graphic(ui, graphic_rect, view.total, view.graphic_animation);
}

fn show_gear(ui: &mut egui::Ui, rect: Rect, options_animation: f32, toggle_options: &mut bool) {
    let response = ui.interact(rect, Id::new("v03_options_gear"), Sense::click());
    *toggle_options |= response.clicked();
    let open = options_animation > 0.001;
    let fill = if open {
        alpha(PINK, 40)
    } else {
        Color32::from_rgb(34, 48, 77)
    };
    let foreground = if open { PINK_LIGHT } else { HAIR };
    let border = if open { PINK_LIGHT } else { alpha(HAIR, 85) };
    ui.painter().rect(
        rect,
        Rounding::same(11.0),
        fill,
        Stroke::new(1.0_f32, border),
    );
    paint_gear(
        ui.painter(),
        rect.center(),
        10.0,
        foreground,
        fill,
        options_animation * GEAR_OPEN_ANGLE_DEGREES * std::f32::consts::PI / 180.0,
    );
}

#[allow(clippy::too_many_lines)]
fn show_settings_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    view: SettingsView,
    renderer: &Arc<Mutex<GlassRenderer>>,
) -> InterfaceActions {
    let mut actions = InterfaceActions::default();
    let panel_alpha = (255.0 * view.options_animation.clamp(0.0, 1.0)) as u8;
    let border = if view.cover_open { RED_BRIGHT } else { PINK };
    let fill = if view.cover_open {
        mix(PANEL_LIGHT, RED, 0.10 + view.pulse * 0.08)
    } else {
        PANEL_LIGHT
    };
    ui.painter().rect(
        panel_rect,
        Rounding {
            nw: 20.0,
            ne: 20.0,
            sw: 0.0,
            se: 0.0,
        },
        alpha(fill, panel_alpha),
        Stroke::new(1.0_f32, alpha(border, panel_alpha)),
    );

    if view.cover_open && !view.confirming {
        let beacon_alpha = (35.0 + view.pulse * 80.0) as u8;
        ui.painter().rect(
            panel_rect.shrink(2.0),
            Rounding {
                nw: 18.0,
                ne: 18.0,
                sw: 0.0,
                se: 0.0,
            },
            alpha(RED, beacon_alpha),
            Stroke::NONE,
        );
    }

    let header_rect = Rect::from_min_size(panel_rect.min, Vec2::new(panel_rect.width(), 44.0));
    ui.painter().line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(1.0_f32, alpha(HAIR, 34)),
    );
    ui.painter().text(
        Pos2::new(header_rect.left() + 18.0, header_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Paramètres",
        egui::FontId::proportional(17.0),
        WHITE,
    );
    let close_rect = Rect::from_center_size(
        Pos2::new(header_rect.right() - 14.0 - 16.0, header_rect.center().y),
        Vec2::splat(32.0),
    );
    let close_sense = if view.confirming {
        Sense::hover()
    } else {
        Sense::click()
    };
    let close_response = ui.interact(close_rect, Id::new("v03_close_settings"), close_sense);
    actions.close_options = close_response.clicked() && !view.confirming;
    paint_close_icon(ui, close_rect, MUTED);

    let drag_rect = Rect::from_min_max(
        header_rect.min,
        Pos2::new(close_rect.left() - 8.0, header_rect.bottom()),
    );
    let drag_sense = if view.native_wayland || view.confirming {
        Sense::hover()
    } else {
        Sense::drag()
    };
    let drag_response = ui.interact(drag_rect, Id::new("v03_settings_drag"), drag_sense);
    actions.start_drag = drag_response.drag_started() && !view.native_wayland && !view.confirming;

    let body_x = panel_rect.left() + 18.0;
    let body_width = panel_rect.width() - 36.0;
    let always_rect = Rect::from_min_size(
        Pos2::new(body_x, panel_rect.top() + 60.0),
        Vec2::new(body_width, 42.0),
    );
    ui.painter().text(
        Pos2::new(always_rect.left(), always_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Toujours au-dessus",
        egui::FontId::proportional(15.0),
        TEXT,
    );
    let toggle_rect = Rect::from_center_size(
        Pos2::new(always_rect.right() - 24.0, always_rect.center().y),
        Vec2::new(48.0, 28.0),
    );
    let toggle_sense = if view.confirming {
        Sense::hover()
    } else {
        Sense::click()
    };
    let toggle_response = ui.interact(
        toggle_rect,
        Id::new("v03_always_on_top_switch"),
        toggle_sense,
    );
    if toggle_response.clicked() && !view.confirming {
        actions.always_on_top = Some(!view.always_on_top);
    }
    paint_toggle(ui, toggle_rect, view.always_on_top, view.toggle_animation);

    ui.painter().text(
        Pos2::new(body_x, panel_rect.top() + 114.0),
        egui::Align2::LEFT_TOP,
        "Mode d’affichage",
        egui::FontId::proportional(12.0),
        MUTED,
    );
    let mode_rect = Rect::from_min_size(
        Pos2::new(body_x, panel_rect.top() + 135.0),
        Vec2::new(body_width, 46.0),
    );
    show_mode_switch(ui, mode_rect, view, &mut actions);

    let separator_y = panel_rect.top() + 193.0;
    ui.painter().line_segment(
        [
            Pos2::new(body_x, separator_y),
            Pos2::new(body_x + body_width, separator_y),
        ],
        Stroke::new(1.0_f32, alpha(HAIR, 34)),
    );
    ui.painter().text(
        Pos2::new(body_x, panel_rect.top() + 206.0),
        egui::Align2::LEFT_TOP,
        "Reset sécurisé",
        egui::FontId::proportional(15.0),
        TEXT,
    );
    ui.painter().text(
        Pos2::new(body_x, panel_rect.top() + 228.0),
        egui::Align2::LEFT_TOP,
        "Ouvre la protection avant d’accéder au bouton.",
        egui::FontId::proportional(12.0),
        MUTED,
    );

    show_reset_assembly(
        ui,
        panel_rect,
        body_x,
        body_width,
        view,
        renderer,
        &mut actions,
    );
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
        alpha(INK, 136),
        Stroke::new(1.0_f32, alpha(HAIR, 46)),
    );
    let inner = rect.shrink2(Vec2::new(5.0, 5.0));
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
        let sense = if view.confirming {
            Sense::hover()
        } else {
            Sense::click()
        };
        let response = ui.interact(button_rect, Id::new(("v03_mode", index)), sense);
        if response.clicked() && !view.confirming {
            actions.mode = Some(mode);
        }
        let active = view.mode == mode;
        if active {
            ui.painter().rect(
                button_rect,
                Rounding::same(8.0),
                alpha(BLUE, 36),
                Stroke::new(1.0_f32, BLUE),
            );
        }
        ui.painter().text(
            button_rect.center(),
            egui::Align2::CENTER_CENTER,
            if mode == DisplayMode::Compact {
                "Compact"
            } else {
                "Normal"
            },
            egui::FontId::proportional(14.0),
            if active { WHITE } else { MUTED },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn show_reset_assembly(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    body_x: f32,
    body_width: f32,
    view: SettingsView,
    renderer: &Arc<Mutex<GlassRenderer>>,
    actions: &mut InterfaceActions,
) {
    let stage_rect = Rect::from_min_size(
        Pos2::new(body_x, panel_rect.top() + 303.0),
        Vec2::new(body_width, 74.0),
    );
    let cover_rect = stage_rect.expand(10.0);
    let reset_sense = if view.cover_open && !view.confirming {
        Sense::click()
    } else {
        Sense::hover()
    };
    let reset_response = ui.interact(stage_rect, Id::new("v03_reset_button"), reset_sense);
    if reset_response.clicked() && view.cover_open && !view.confirming {
        actions.request_reset = true;
    }
    let pulse_alpha = (136.0 + view.pulse * 119.0) as u8;
    let reset_fill = if view.cover_open {
        mix(RED, RED_BRIGHT, 0.35 + view.pulse * 0.35)
    } else {
        Color32::from_rgb(63, 20, 32)
    };
    ui.painter().rect(
        stage_rect,
        Rounding::same(13.0),
        reset_fill,
        Stroke::new(
            2.0_f32,
            if view.cover_open {
                alpha(PINK_LIGHT, pulse_alpha)
            } else {
                Color32::from_rgb(127, 29, 45)
            },
        ),
    );
    ui.painter().text(
        stage_rect.center(),
        egui::Align2::CENTER_CENTER,
        "⏻  RESET",
        egui::FontId::proportional(20.0),
        if view.cover_open {
            WHITE
        } else {
            Color32::from_rgb(232, 163, 173)
        },
    );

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
    ui.painter().rect_filled(stem_rect, 0.0, METAL);
    let button_rect = Rect::from_min_size(
        Pos2::new(
            stage_rect.center().x - OPEN_HERE_SIZE.x * 0.5,
            stem_rect.bottom(),
        ),
        OPEN_HERE_SIZE,
    );
    let button_sense = if view.confirming {
        Sense::hover()
    } else {
        Sense::click()
    };
    let button_response = ui.interact(button_rect, Id::new("v03_open_here"), button_sense);
    if button_response.clicked() && !view.confirming {
        actions.toggle_cover = true;
    }
    let button_fill = if view.cover_open {
        Color32::from_rgb(51, 65, 85)
    } else {
        Color32::from_rgb(226, 232, 240)
    };
    ui.painter().rect(
        button_rect,
        Rounding::same(8.0),
        button_fill,
        Stroke::new(1.0_f32, alpha(WHITE, 136)),
    );
    ui.painter().text(
        button_rect.center() + Vec2::new(0.0, if view.cover_open { 3.0 } else { 0.0 }),
        egui::Align2::CENTER_CENTER,
        "open here",
        egui::FontId::proportional(12.0),
        if view.cover_open {
            WHITE
        } else {
            Color32::from_rgb(15, 23, 42)
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn show_confirmation_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    value: &mut String,
    error: Option<&str>,
    reset_in_flight: bool,
    renderer: &Arc<Mutex<GlassRenderer>>,
) -> InterfaceActions {
    let mut actions = InterfaceActions::default();
    ui.interact(
        panel_rect,
        Id::new("v03_confirmation_blocker"),
        Sense::click(),
    );
    let callback_renderer = Arc::clone(renderer);
    let callback = egui_glow::CallbackFn::new(move |info, painter| {
        rendering::lock_renderer(&callback_renderer).paint_confirmation(
            painter.gl(),
            &info,
            panel_rect,
        );
    });
    ui.painter().add(egui::PaintCallback {
        rect: panel_rect,
        callback: Arc::new(callback),
    });

    let form_rect = Rect::from_center_size(panel_rect.center(), Vec2::new(300.0, 320.0));
    ui.painter().rect(
        form_rect,
        Rounding::same(18.0),
        PANEL_LIGHT,
        Stroke::new(1.0_f32, alpha(PINK_LIGHT, 136)),
    );
    let content_x = form_rect.left() + 22.0;
    let content_width = form_rect.width() - 44.0;
    ui.painter().text(
        Pos2::new(content_x, form_rect.top() + 22.0),
        egui::Align2::LEFT_TOP,
        "RESET SÉCURISÉ",
        egui::FontId::proportional(12.0),
        PINK_LIGHT,
    );
    ui.painter().text(
        Pos2::new(content_x, form_rect.top() + 44.0),
        egui::Align2::LEFT_TOP,
        "Confirmer le Reset",
        egui::FontId::proportional(23.0),
        WHITE,
    );
    ui.painter().text(
        Pos2::new(content_x, form_rect.top() + 90.0),
        egui::Align2::LEFT_TOP,
        "Entrez votre nombre de clics",
        egui::FontId::proportional(15.0),
        TEXT,
    );

    let input_rect = Rect::from_min_size(
        Pos2::new(content_x, form_rect.top() + 120.0),
        Vec2::new(content_width, 52.0),
    );
    ui.painter().rect(
        input_rect,
        Rounding::same(11.0),
        alpha(INK, 204),
        Stroke::new(2.0_f32, if error.is_some() { RED_BRIGHT } else { BLUE }),
    );
    let input_response = ui.put(
        input_rect.shrink2(Vec2::new(14.0, 8.0)),
        egui::TextEdit::singleline(value)
            .id(Id::new("v03_confirmation_input"))
            .font(egui::FontId::monospace(24.0))
            .text_color(WHITE)
            .horizontal_align(egui::Align::Center)
            .frame(false)
            .hint_text("Nombre de clics")
            .desired_width(input_rect.width() - 28.0),
    );
    if input_response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        actions.confirm_reset = true;
    }

    let message = error.unwrap_or("La valeur actuelle exacte est requise.");
    ui.painter().text(
        Pos2::new(content_x, form_rect.top() + 182.0),
        egui::Align2::LEFT_TOP,
        message,
        egui::FontId::proportional(12.0),
        if error.is_some() { PINK_LIGHT } else { MUTED },
    );

    let buttons_y = form_rect.top() + 238.0;
    let gap = 10.0;
    let button_width = (content_width - gap) * 0.5;
    let cancel_rect = Rect::from_min_size(
        Pos2::new(content_x, buttons_y),
        Vec2::new(button_width, 42.0),
    );
    let confirm_rect = Rect::from_min_size(
        Pos2::new(cancel_rect.right() + gap, buttons_y),
        Vec2::new(button_width, 42.0),
    );
    let sense = if reset_in_flight {
        Sense::hover()
    } else {
        Sense::click()
    };
    let cancel_response = ui.interact(cancel_rect, Id::new("v03_cancel_reset"), sense);
    let confirm_response = ui.interact(confirm_rect, Id::new("v03_confirm_reset"), sense);
    actions.cancel_reset = cancel_response.clicked() && !reset_in_flight;
    actions.confirm_reset |= confirm_response.clicked() && !reset_in_flight;
    paint_action_button(ui, cancel_rect, "Annuler", PANEL, BORDER, TEXT);
    paint_action_button(
        ui,
        confirm_rect,
        if reset_in_flight { "…" } else { "Confirmer" },
        RED,
        PINK_LIGHT,
        WHITE,
    );

    actions
}

fn paint_action_button(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    fill: Color32,
    border: Color32,
    text: Color32,
) {
    ui.painter().rect(
        rect,
        Rounding::same(10.0),
        fill,
        Stroke::new(1.0_f32, border),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.0),
        text,
    );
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

fn paint_toggle(ui: &mut egui::Ui, rect: Rect, checked: bool, animation: f32) {
    ui.painter().rect(
        rect,
        Rounding::same(14.0),
        if checked { alpha(BLUE, 50) } else { TOGGLE_OFF },
        Stroke::new(1.0_f32, if checked { BLUE } else { BORDER }),
    );
    let radius = 10.0;
    let left_x = rect.left() + 3.0 + radius;
    let right_x = rect.right() - 3.0 - radius;
    let center = Pos2::new(lerp(left_x, right_x, animation), rect.center().y);
    ui.painter()
        .circle_filled(center, radius, if checked { BLUE } else { MUTED });
}

fn paint_hinge(ui: &mut egui::Ui, stage_rect: Rect, left: bool) {
    let x = if left {
        stage_rect.left() + 20.0
    } else {
        stage_rect.right() - 62.0
    };
    let rect = Rect::from_min_size(Pos2::new(x, stage_rect.top() - 25.0), Vec2::new(42.0, 29.0));
    let top = Rect::from_min_size(rect.min + Vec2::new(5.0, 0.0), Vec2::new(32.0, 10.0));
    let bottom = Rect::from_min_size(
        Pos2::new(rect.left(), rect.bottom() - 17.0),
        Vec2::new(42.0, 17.0),
    );
    ui.painter().rect(
        top,
        Rounding::same(4.0),
        METAL,
        Stroke::new(1.0_f32, alpha(WHITE, 85)),
    );
    ui.painter().rect(
        bottom,
        Rounding::same(7.0),
        Color32::from_rgb(71, 85, 105),
        Stroke::new(1.0_f32, alpha(WHITE, 102)),
    );
    for offset in HINGE_SCREW_OFFSETS {
        ui.painter().circle_filled(
            Pos2::new(rect.left() + offset, bottom.top() + HINGE_SCREW_CENTER_Y),
            2.5,
            Color32::from_rgb(30, 41, 59),
        );
    }
}

#[derive(Clone, Copy)]
enum GraphicShape {
    Diamond,
    Circle,
    Cross,
    Square,
    Blade,
    Shield,
    Orbit,
}

#[derive(Clone, Copy)]
struct GraphicStyle {
    accent: Color32,
    secondary: Color32,
    symbol: &'static str,
    shape: GraphicShape,
}

fn graphic_style(index: usize) -> GraphicStyle {
    match index % VISUAL_NAMES.len() {
        0 => GraphicStyle {
            accent: PINK,
            secondary: HAIR,
            symbol: "B",
            shape: GraphicShape::Diamond,
        },
        1 => GraphicStyle {
            accent: Color32::from_rgb(183, 140, 255),
            secondary: HAIR,
            symbol: "CS",
            shape: GraphicShape::Circle,
        },
        2 => GraphicStyle {
            accent: PINK_LIGHT,
            secondary: SKIN,
            symbol: "PD",
            shape: GraphicShape::Cross,
        },
        3 => GraphicStyle {
            accent: Color32::from_rgb(245, 130, 32),
            secondary: SKIN,
            symbol: "S",
            shape: GraphicShape::Square,
        },
        4 => GraphicStyle {
            accent: BLUE,
            secondary: HAIR,
            symbol: "É",
            shape: GraphicShape::Blade,
        },
        5 => GraphicStyle {
            accent: PINK,
            secondary: SKIN,
            symbol: "F",
            shape: GraphicShape::Square,
        },
        6 => GraphicStyle {
            accent: PINK,
            secondary: WHITE,
            symbol: "iWD",
            shape: GraphicShape::Shield,
        },
        7 => GraphicStyle {
            accent: Color32::from_rgb(58, 164, 117),
            secondary: WHITE,
            symbol: "✓",
            shape: GraphicShape::Circle,
        },
        8 => GraphicStyle {
            accent: BLUE,
            secondary: HAIR,
            symbol: "SP",
            shape: GraphicShape::Orbit,
        },
        _ => GraphicStyle {
            accent: PINK,
            secondary: HAIR,
            symbol: "D",
            shape: GraphicShape::Diamond,
        },
    }
}

fn paint_graphic(ui: &mut egui::Ui, rect: Rect, total: u64, animation: f32) {
    let index = visual_index(total);
    let style = graphic_style(index);
    let opacity = animation.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - opacity).powi(3);
    let animated_rect = Rect::from_center_size(
        rect.center() + Vec2::new(0.0, 7.0 * (1.0 - eased)),
        rect.size() * (0.97 + 0.03 * eased),
    );
    ui.painter().rect(
        animated_rect,
        Rounding::same(12.0),
        alpha(style.accent, 18).gamma_multiply(eased),
        Stroke::new(1.0_f32, alpha(style.accent, 102).gamma_multiply(eased)),
    );
    let icon_rect =
        Rect::from_min_size(animated_rect.min + Vec2::new(12.0, 7.0), Vec2::splat(46.0));
    paint_abstract_graphic(ui, icon_rect, style, eased);
    let text_x = icon_rect.right() + 12.0;
    ui.painter().text(
        Pos2::new(text_x, animated_rect.top() + 17.0),
        egui::Align2::LEFT_CENTER,
        visual_name(total),
        egui::FontId::proportional(14.0),
        WHITE.gamma_multiply(eased),
    );
    ui.painter().text(
        Pos2::new(text_x, animated_rect.top() + 39.0),
        egui::Align2::LEFT_CENTER,
        format!(
            "Visuel {} / {}",
            index % VISUAL_NAMES.len() + 1,
            VISUAL_NAMES.len()
        ),
        egui::FontId::proportional(11.0),
        MUTED.gamma_multiply(eased),
    );
}

fn paint_abstract_graphic(ui: &mut egui::Ui, rect: Rect, style: GraphicStyle, opacity: f32) {
    let opacity = opacity.clamp(0.0, 1.0);
    let outer = rect.shrink(3.0);
    let rounding = match style.shape {
        GraphicShape::Circle | GraphicShape::Orbit => Rounding::same(outer.width() * 0.5),
        GraphicShape::Shield => Rounding {
            nw: 14.0,
            ne: 14.0,
            sw: 20.0,
            se: 20.0,
        },
        _ => Rounding::same(10.0),
    };
    let angle = match style.shape {
        GraphicShape::Diamond => 45.0_f32.to_radians(),
        GraphicShape::Blade => -8.0_f32.to_radians(),
        _ => 0.0,
    };
    let points = rounded_rect_points(outer, rounding, angle);
    paint_gradient_polygon(ui.painter(), &points, outer, style, opacity);

    let inner = rect.shrink(9.0);
    let inner_stroke = Stroke::new(1.0_f32, alpha(style.secondary, 153).gamma_multiply(opacity));
    if matches!(style.shape, GraphicShape::Square) {
        ui.painter().rect(
            inner,
            Rounding::same(4.0),
            Color32::TRANSPARENT,
            inner_stroke,
        );
    } else {
        ui.painter()
            .circle_stroke(inner.center(), inner.width() * 0.5, inner_stroke);
    }
    if matches!(style.shape, GraphicShape::Orbit) {
        ui.painter().circle_filled(
            Pos2::new(rect.right() - 3.5, rect.top() + 10.5),
            3.5,
            style.secondary.gamma_multiply(opacity),
        );
    }
    let font_size = if style.symbol.chars().count() > 2 {
        10.12
    } else {
        14.72
    };
    let font = egui::FontId::proportional(font_size);
    ui.painter().text(
        rect.center() + Vec2::new(0.0, 2.0),
        egui::Align2::CENTER_CENTER,
        style.symbol,
        font.clone(),
        Color32::BLACK.gamma_multiply(0.8 * opacity),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        style.symbol,
        font.clone(),
        style.accent.gamma_multiply(0.35 * opacity),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        style.symbol,
        font,
        style.secondary.gamma_multiply(opacity),
    );
}

fn paint_gradient_polygon(
    painter: &egui::Painter,
    points: &[Pos2],
    bounds: Rect,
    style: GraphicStyle,
    opacity: f32,
) {
    if points.len() < 3 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(
        bounds.center(),
        graphic_gradient_color(bounds.center(), bounds, style, opacity),
    );
    for point in points {
        mesh.colored_vertex(
            *point,
            graphic_gradient_color(*point, bounds, style, opacity),
        );
    }
    for index in 0..points.len() {
        mesh.add_triangle(0, index as u32 + 1, ((index + 1) % points.len()) as u32 + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::Path(egui::epaint::PathShape {
        points: points.to_vec(),
        closed: true,
        fill: Color32::TRANSPARENT,
        stroke: Stroke::new(2.0_f32, style.accent.gamma_multiply(opacity)),
    }));
}

fn graphic_gradient_color(point: Pos2, bounds: Rect, style: GraphicStyle, opacity: f32) -> Color32 {
    let x = ((point.x - bounds.left()) / bounds.width().max(1.0)).clamp(0.0, 1.0);
    let y = ((point.y - bounds.top()) / bounds.height().max(1.0)).clamp(0.0, 1.0);
    let amount = (0.35 * x + 0.65 * y).clamp(0.0, 1.0);
    let color = mix(style.accent, INK, amount);
    let alpha_value = lerp(56.0, 204.0, amount) * opacity;
    alpha(color, alpha_value as u8)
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

fn paint_gear(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    color: Color32,
    hole_color: Color32,
    angle: f32,
) {
    for index in 0..8 {
        let tooth_angle = angle + index as f32 * std::f32::consts::TAU / 8.0;
        let half_tooth = 0.16;
        let points = vec![
            polar(center, radius * 0.58, tooth_angle - half_tooth),
            polar(center, radius, tooth_angle - half_tooth),
            polar(center, radius, tooth_angle + half_tooth),
            polar(center, radius * 0.58, tooth_angle + half_tooth),
        ];
        painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    }
    painter.circle_filled(center, radius * 0.60, color);
    painter.circle_filled(center, radius * 0.25, hole_color);
}

fn polar(center: Pos2, radius: f32, angle: f32) -> Pos2 {
    center + Vec2::new(radius * angle.cos(), radius * angle.sin())
}

fn paint_fitted_total(ui: &mut egui::Ui, rect: Rect, formatted: &str, font_size: f32) {
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        formatted,
        egui::FontId::monospace(font_size),
        WHITE,
    );
}

fn main_rect_at(origin: Pos2, layout: Layout) -> Rect {
    Rect::from_min_size(origin + layout.main_offset, layout.main_size)
}

fn panel_rect_at(origin: Pos2, layout: Layout, options_animation: f32) -> Rect {
    Rect::from_min_size(
        origin + layout.panel_offset + Vec2::new(0.0, 12.0 * (1.0 - options_animation)),
        SETTINGS_SIZE,
    )
}

fn viewport_origin(anchor: MainAnchor, layout: Layout) -> Pos2 {
    Pos2::new(
        anchor.center_x - layout.viewport_size.x * 0.5,
        anchor.bottom_y - layout.viewport_size.y,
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
        .collect()
}

fn confirmation_matches(value: &str, total: u64) -> bool {
    !value.is_empty() && value.parse::<u64>() == Ok(total)
}

fn fitted_font_size(text: &str, max_width: f32, preferred_size: f32) -> f32 {
    let estimated_width_at_one_px = text.chars().count().max(1) as f32 * 0.6;
    (max_width / estimated_width_at_one_px)
        .floor()
        .clamp(12.0, preferred_size)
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
    let color = color.to_opaque();
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn mix(first: Color32, second: Color32, amount: f32) -> Color32 {
    let amount = amount.clamp(0.0, 1.0);
    let a = first.to_opaque().to_array();
    let b = second.to_opaque().to_array();
    Color32::from_rgba_unmultiplied(
        lerp(a[0] as f32, b[0] as f32, amount) as u8,
        lerp(a[1] as f32, b[1] as f32, amount) as u8,
        lerp(a[2] as f32, b[2] as f32, amount) as u8,
        255,
    )
}

fn lock_shared(shared: &Arc<Mutex<SharedState>>) -> MutexGuard<'_, SharedState> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validated_dimensions_are_exact() {
        assert_eq!(NORMAL_SIZE, Vec2::new(360.0, 202.0));
        assert_eq!(COMPACT_SIZE, Vec2::new(250.0, 80.0));
        assert_eq!(SETTINGS_SIZE, Vec2::new(360.0, 560.0));
        assert_eq!(GEAR_SIZE, 38.0);
        assert_eq!(OPEN_HERE_SIZE, Vec2::new(104.0, 32.0));
        assert_eq!(HINGE_SCREW_OFFSETS, [9.5, 32.5]);
        assert_eq!(HINGE_SCREW_CENTER_Y, 8.5);
        assert_eq!(COMPACT_TEXT_WIDTH, 172.0);
        assert_eq!(crate::core::VISUAL_INTERVAL, 2_000);
    }

    #[test]
    fn closed_layouts_match_the_mockup() {
        let normal = Layout::compute(1.0, false);
        assert_eq!(normal.viewport_size, NORMAL_SIZE);
        assert_eq!(normal.main_size, NORMAL_SIZE);
        assert_eq!(normal.main_offset, Vec2::ZERO);
        let compact = Layout::compute(0.0, false);
        assert_eq!(compact.viewport_size, COMPACT_SIZE);
        assert_eq!(compact.main_size, COMPACT_SIZE);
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
            assert_eq!(opened.viewport_size.x, 360.0);
            assert_eq!(opened.viewport_size.y, closed.main_size.y + 560.0);
        }
    }

    #[test]
    fn compact_panel_overflows_fifty_five_pixels_on_each_side() {
        let layout = Layout::compute(0.0, true);
        assert_eq!(layout.viewport_size, Vec2::new(360.0, 640.0));
        assert_eq!(layout.main_offset, Vec2::new(55.0, 560.0));
        assert_eq!(layout.panel_offset, Vec2::ZERO);
        assert_eq!(layout.main_offset.x, 55.0);
        assert_eq!(
            layout.viewport_size.x - layout.main_offset.x - layout.main_size.x,
            55.0
        );
    }

    #[test]
    fn totals_use_french_thousands_groups_and_fit() {
        assert_eq!(format_total(0), "0");
        assert_eq!(format_total(12_847), "12\u{202f}847");
        assert_eq!(format_total(123_456_789), "123\u{202f}456\u{202f}789");
        assert!(fitted_font_size(&format_total(123_456_789), COMPACT_TEXT_WIDTH, 44.0) >= 12.0);
        assert_eq!(fitted_font_size("0", COMPACT_TEXT_WIDTH, 44.0), 44.0);
    }

    #[test]
    fn reset_confirmation_requires_the_exact_current_total() {
        assert_eq!(sanitize_confirmation_value("12a-3 4"), "1234");
        assert!(confirmation_matches("12345", 12_345));
        assert!(confirmation_matches("00123", 123));
        assert!(!confirmation_matches("", 0));
        assert!(!confirmation_matches("123", 124));
        assert!(!confirmation_matches("18446744073709551616", u64::MAX));
        assert!(!confirmation_matches("12x", 12));
    }

    #[test]
    fn always_on_top_maps_to_the_native_window_level() {
        assert_eq!(window_level(true), WindowLevel::AlwaysOnTop);
        assert_eq!(window_level(false), WindowLevel::Normal);
    }

    #[test]
    fn all_ten_abstract_graphics_have_styles() {
        for (index, name) in VISUAL_NAMES.iter().enumerate() {
            let style = graphic_style(index);
            assert!(!style.symbol.is_empty());
            assert!(!name.is_empty());
        }
        assert_eq!(graphic_style(10).symbol, graphic_style(0).symbol);
    }
}

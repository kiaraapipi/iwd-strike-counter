use crate::{
    audio::{AudioPlayer, DisabledAudio},
    capture::CaptureHandle,
    core::{visual_index, visual_name, SharedState},
    message::{AppEvent, SaveCommand},
    saver::SaverHandle,
};
use eframe::egui::viewport::WindowLevel;
use eframe::egui::{
    self, Color32, CursorIcon, Id, Pos2, Rect, Rounding, Sense, Stroke, Vec2, ViewportCommand,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, TryRecvError},
    Arc, Mutex, MutexGuard,
};

pub const WIDGET_WIDTH: f32 = 168.0;
pub const WIDGET_HEIGHT: f32 = 96.0;
pub const OPTIONS_HEIGHT: f32 = 112.0;
pub const OPEN_HEIGHT: f32 = WIDGET_HEIGHT + OPTIONS_HEIGHT;
pub const SCREEN_MARGIN: f32 = 16.0;

const HEADER_HEIGHT: f32 = 16.0;
const DRAG_WIDTH: f32 = 82.0;
const CORNER_RADIUS: f32 = 6.5;
const PANEL_ANIMATION_SECONDS: f32 = 0.18;
const GEAR_OPEN_ANGLE_DEGREES: f32 = 35.0;

const PINK: Color32 = Color32::from_rgb(240, 46, 145);
const PINK_DARK: Color32 = Color32::from_rgb(58, 32, 68);
const NAVY: Color32 = Color32::from_rgb(17, 28, 56);
const PANEL: Color32 = Color32::from_rgb(22, 36, 66);
const SEAMS: Color32 = Color32::from_rgb(8, 15, 34);
const WHITE: Color32 = Color32::WHITE;
const HAIR: Color32 = Color32::from_rgb(246, 198, 220);
const SKIN: Color32 = Color32::from_rgb(245, 230, 227);
const LIPS: Color32 = Color32::from_rgb(200, 141, 159);
const MUTED: Color32 = Color32::from_rgb(156, 169, 199);
const AMBER: Color32 = Color32::from_rgb(246, 200, 95);
const AMBER_DARK: Color32 = Color32::from_rgb(58, 51, 36);
const GREEN: Color32 = Color32::from_rgb(126, 226, 184);
const ERROR: Color32 = Color32::from_rgb(255, 110, 130);
const RESET_RED: Color32 = Color32::from_rgb(200, 40, 60);
const RESET_HOVER: Color32 = Color32::from_rgb(232, 55, 78);
const RESET_BORDER: Color32 = Color32::from_rgb(255, 126, 146);
const RESET_DARK: Color32 = Color32::from_rgb(103, 32, 45);
const TOGGLE_OFF: Color32 = Color32::from_rgb(38, 51, 78);
const BORDER: Color32 = Color32::from_rgb(83, 97, 126);
const SEAM: Color32 = Color32::from_rgb(128, 34, 91);

const RESET_BUTTON_STYLE: ButtonStyle = ButtonStyle {
    fill: RESET_RED,
    hover_fill: RESET_HOVER,
    border: RESET_BORDER,
    text: WHITE,
    font_size: 7.5,
};

const CANCEL_BUTTON_STYLE: ButtonStyle = ButtonStyle {
    fill: PANEL,
    hover_fill: PINK_DARK,
    border: BORDER,
    text: WHITE,
    font_size: 6.0,
};

const CONFIRM_BUTTON_STYLE: ButtonStyle = ButtonStyle {
    fill: RESET_RED,
    hover_fill: RESET_HOVER,
    border: RESET_BORDER,
    text: WHITE,
    font_size: 6.0,
};

#[derive(Clone, Copy)]
struct ButtonStyle {
    fill: Color32,
    hover_fill: Color32,
    border: Color32,
    text: Color32,
    font_size: f32,
}

#[derive(Default)]
struct MainActions {
    toggle_options: bool,
    request_reset: bool,
    cancel_reset: bool,
    confirm_reset: bool,
    start_drag: bool,
}

#[derive(Default)]
struct OptionsActions {
    close: bool,
    start_drag: bool,
}

struct MainView<'a> {
    total: u64,
    status: Option<&'a str>,
    warning: Option<&'a str>,
    visual: &'a str,
    confirm_reset: bool,
    reset_in_flight: bool,
    panel_animation: f32,
}

pub struct ClickerApp {
    shared: Arc<Mutex<SharedState>>,
    events: Receiver<AppEvent>,
    command_tx: Sender<SaveCommand>,
    _saver: SaverHandle,
    capture: Option<CaptureHandle>,
    total: u64,
    visual_index: usize,
    audio: DisabledAudio,
    capture_error: Option<String>,
    capture_ignore: Arc<AtomicBool>,
    ignore_clicks: bool,
    unsuspend_after_drain: bool,
    confirm_reset: bool,
    reset_in_flight: bool,
    positioned: bool,
    show_options: bool,
    always_on_top: bool,
    applied_panel_height: f32,
    panel_anchor_top: Option<f32>,
    last_options_target: bool,
    status: Option<String>,
    warning: Option<String>,
}

impl ClickerApp {
    pub fn new(
        shared: Arc<Mutex<SharedState>>,
        events: Receiver<AppEvent>,
        saver: SaverHandle,
        capture: Option<CaptureHandle>,
        capture_ignore: Arc<AtomicBool>,
        startup_warning: Option<String>,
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
            audio: DisabledAudio,
            capture_error,
            capture_ignore,
            ignore_clicks: false,
            unsuspend_after_drain: false,
            confirm_reset: false,
            reset_in_flight: false,
            positioned: false,
            show_options: false,
            always_on_top: true,
            applied_panel_height: 0.0,
            panel_anchor_top: None,
            last_options_target: false,
            status: None,
            warning: startup_warning,
        }
    }

    fn request_reset(&mut self) {
        self.confirm_reset = true;
        self.reset_in_flight = false;
        self.show_options = false;
        self.suspend_capture();
    }

    fn cancel_reset(&mut self) {
        self.confirm_reset = false;
        self.reset_in_flight = false;
        self.unsuspend_after_drain = true;
    }

    fn confirm_reset(&mut self) {
        if self.reset_in_flight {
            return;
        }
        self.reset_in_flight = true;
        if let Err(error) = self.command_tx.send(SaveCommand::Reset) {
            self.reset_in_flight = false;
            self.confirm_reset = false;
            self.unsuspend_after_drain = true;
            self.status = Some(format!("Reset impossible : {error}"));
        }
    }

    fn suspend_capture(&mut self) {
        self.ignore_clicks = true;
        self.unsuspend_after_drain = false;
        self.capture_ignore.store(true, Ordering::SeqCst);
    }

    fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::Click => {
                if self.ignore_clicks {
                    return;
                }
                let mut outcome = None;
                let mut counter_error = None;
                {
                    let mut state = lock_shared(&self.shared);
                    match state.counter.register_click() {
                        Ok(click) => {
                            state.dirty = true;
                            outcome = Some(click);
                        }
                        Err(error) => counter_error = Some(error.to_string()),
                    }
                }
                if let Some(click) = outcome {
                    self.total = click.total;
                    self.visual_index = click.visual_index;
                    if let Some(milestone) = click.milestone {
                        self.audio.play(milestone);
                    }
                }
                if let Some(error) = counter_error {
                    self.status = Some(error);
                }
            }
            AppEvent::CaptureStopped(error) => {
                self.capture_error = Some(error);
            }
            AppEvent::SaveFailed(error) => {
                self.status = Some(error);
            }
            AppEvent::ResetFinished(result) => {
                self.confirm_reset = false;
                self.reset_in_flight = false;
                self.unsuspend_after_drain = true;
                match result {
                    Ok(warning) => {
                        self.total = 0;
                        self.visual_index = 0;
                        self.status = Some("Compteur réinitialisé.".into());
                        self.warning = warning;
                    }
                    Err(error) => {
                        self.status = Some(format!("Reset impossible : {error}"));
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

    fn position_once(&mut self, ctx: &egui::Context) {
        if self.positioned {
            return;
        }
        let screen = ctx.input(|input| input.screen_rect);
        if screen.width() > 0.0 && screen.height() > 0.0 {
            let position = egui::pos2(
                (screen.right() - WIDGET_WIDTH - SCREEN_MARGIN).max(screen.left()),
                (screen.bottom() - WIDGET_HEIGHT - SCREEN_MARGIN).max(screen.top()),
            );
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(position));
        }
        self.positioned = true;
    }

    fn capture_panel_anchor(&mut self, ctx: &egui::Context) {
        if self.panel_anchor_top.is_some() {
            return;
        }
        self.panel_anchor_top = viewport_rect(ctx)
            .map(|rect| main_top_from_viewport(rect.min.y, self.applied_panel_height));
    }

    fn sync_viewport_to_panel(&mut self, ctx: &egui::Context, panel_height: f32) {
        let panel_height = panel_height.clamp(0.0, OPTIONS_HEIGHT);
        let previous_height = self.applied_panel_height;
        if panel_height == previous_height {
            return;
        }
        let Some(viewport_rect) = viewport_rect(ctx) else {
            return;
        };
        let main_top = self
            .panel_anchor_top
            .unwrap_or_else(|| main_top_from_viewport(viewport_rect.min.y, previous_height));
        let viewport_top = viewport_top_for_main(main_top, panel_height);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(
            WIDGET_WIDTH,
            WIDGET_HEIGHT + panel_height,
        )));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(
            viewport_rect.min.x,
            viewport_top,
        )));
        self.applied_panel_height = panel_height;
    }

    fn show_interface(&mut self, ctx: &egui::Context, panel_animation: f32) {
        let status = self.status.clone().or_else(|| self.capture_error.clone());
        let warning = self.warning.clone();
        let visual = visual_name(self.total);
        debug_assert_eq!(self.visual_index, visual_index(self.total));
        let view = MainView {
            total: self.total,
            status: status.as_deref(),
            warning: warning.as_deref(),
            visual,
            confirm_reset: self.confirm_reset,
            reset_in_flight: self.reset_in_flight,
            panel_animation,
        };
        let mut main_actions = MainActions::default();
        let mut options_actions = OptionsActions::default();
        let mut always_on_top = self.always_on_top;
        let panel_height = OPTIONS_HEIGHT * panel_animation;

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                let (full_rect, panel_rect, main_rect) =
                    interface_rects(ui.max_rect().min, panel_height);
                ui.set_clip_rect(full_rect);
                paint_interface_background(ui, full_rect, main_rect, panel_height);
                main_actions = show_main_ui(ui, main_rect, &view);
                if panel_height > 2.0 {
                    options_actions =
                        show_options_ui(ui, panel_rect, panel_animation, &mut always_on_top);
                }
            });

        if main_actions.start_drag || options_actions.start_drag {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if main_actions.toggle_options && !self.confirm_reset {
            self.show_options = !self.show_options;
        }
        if main_actions.request_reset && !self.confirm_reset {
            self.request_reset();
        }
        if main_actions.cancel_reset {
            self.cancel_reset();
        }
        if main_actions.confirm_reset {
            self.confirm_reset();
        }
        if options_actions.close {
            self.show_options = false;
        }
        if always_on_top != self.always_on_top {
            self.always_on_top = always_on_top;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(window_level(always_on_top)));
        }
    }
}

impl eframe::App for ClickerApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
        self.position_once(ctx);
        let options_target = self.show_options && !self.confirm_reset;
        if options_target != self.last_options_target {
            self.capture_panel_anchor(ctx);
            self.last_options_target = options_target;
        }
        let linear_animation = ctx.animate_bool_with_time(
            Id::new("attached_options_panel"),
            options_target,
            PANEL_ANIMATION_SECONDS,
        );
        let panel_animation = smoothstep(linear_animation);
        self.sync_viewport_to_panel(ctx, OPTIONS_HEIGHT * panel_animation);
        let target_height = if options_target { OPTIONS_HEIGHT } else { 0.0 };
        let animation_settled = if options_target {
            linear_animation == 1.0
        } else {
            linear_animation == 0.0
        };
        if animation_settled && (self.applied_panel_height - target_height).abs() < 0.001 {
            self.panel_anchor_top = None;
        }
        self.show_interface(ctx, panel_animation);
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

fn show_main_ui(ui: &mut egui::Ui, main_rect: Rect, view: &MainView<'_>) -> MainActions {
    let mut actions = MainActions::default();
    let content_rect = main_rect.shrink(4.0);
    let header_rect = Rect::from_min_size(
        content_rect.min,
        egui::vec2(content_rect.width(), HEADER_HEIGHT),
    );
    let drag_rect = Rect::from_min_size(header_rect.min, egui::vec2(DRAG_WIDTH, HEADER_HEIGHT));
    let reset_rect = Rect::from_min_size(
        egui::pos2(header_rect.right() - 29.5, header_rect.top() + 1.0),
        egui::vec2(29.5, 14.0),
    );
    let gear_rect = Rect::from_min_size(
        egui::pos2(reset_rect.left() - 17.5, reset_rect.top()),
        egui::vec2(15.5, 14.0),
    );

    let can_drag = !panel_is_animating(view.panel_animation);
    let drag_response = ui
        .interact(
            drag_rect,
            Id::new("main_drag_zone"),
            panel_drag_sense(view.panel_animation),
        )
        .on_hover_text("Glisser pour déplacer la fenêtre et son panneau");
    if can_drag && drag_response.hovered() {
        ui.output_mut(|output| output.cursor_icon = CursorIcon::Grab);
    }
    if can_drag && drag_response.is_pointer_button_down_on() {
        ui.output_mut(|output| output.cursor_icon = CursorIcon::Grabbing);
    }
    actions.start_drag = drag_response.drag_started();
    let drag_fill = if drag_response.is_pointer_button_down_on() {
        PINK_DARK
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect(drag_rect, Rounding::same(3.0), drag_fill, Stroke::NONE);
    ui.painter().text(
        drag_rect.left_center() + egui::vec2(2.0, 0.0),
        egui::Align2::LEFT_CENTER,
        "iWD",
        egui::FontId::proportional(10.5),
        PINK,
    );
    paint_drag_dots(
        ui.painter(),
        egui::pos2(drag_rect.right() - 7.0, drag_rect.center().y),
        HAIR,
    );

    let gear_response = ui
        .interact(gear_rect, Id::new("options_gear"), Sense::click())
        .on_hover_text("Ouvrir ou fermer le panneau d’options");
    actions.toggle_options = gear_response.clicked();
    paint_gear_button(ui, gear_rect, &gear_response, view.panel_animation);

    let reset_response = ui
        .interact(
            reset_rect,
            Id::new("reset_emergency_button"),
            Sense::click(),
        )
        .on_hover_text("Réinitialiser le compteur");
    actions.request_reset = reset_response.clicked();
    paint_text_button(ui, reset_rect, &reset_response, "Reset", RESET_BUTTON_STYLE);

    let body_rect = Rect::from_min_size(
        egui::pos2(content_rect.left(), header_rect.bottom() + 2.0),
        egui::vec2(
            content_rect.width(),
            (content_rect.bottom() - header_rect.bottom() - 2.0).max(0.0),
        ),
    );
    if view.confirm_reset {
        show_reset_confirmation(ui, body_rect, view.reset_in_flight, &mut actions);
    } else {
        show_counter(ui, body_rect, view);
    }
    actions
}

fn show_counter(ui: &mut egui::Ui, body_rect: Rect, view: &MainView<'_>) {
    let counter_rect = Rect::from_min_size(body_rect.min, egui::vec2(body_rect.width(), 28.0));
    ui.painter().text(
        egui::pos2(counter_rect.left(), counter_rect.top() + 8.0),
        egui::Align2::LEFT_CENTER,
        "CLICS",
        egui::FontId::proportional(5.0),
        LIPS,
    );
    ui.painter().text(
        egui::pos2(counter_rect.left() + 23.0, counter_rect.center().y + 1.0),
        egui::Align2::LEFT_CENTER,
        format_total(view.total),
        egui::FontId::monospace(16.0),
        WHITE,
    );

    let graphic_rect = Rect::from_min_size(
        egui::pos2(body_rect.left(), counter_rect.bottom() + 2.0),
        egui::vec2(
            body_rect.width(),
            (body_rect.bottom() - counter_rect.bottom() - 2.0).max(0.0),
        ),
    );
    if let Some(message) = view.status.or(view.warning) {
        let color = if view.status.is_some() { ERROR } else { HAIR };
        ui.painter().text(
            graphic_rect.center(),
            egui::Align2::CENTER_CENTER,
            shorten(message, 30),
            egui::FontId::proportional(5.5),
            color,
        );
        ui.interact(graphic_rect, Id::new("status_message"), Sense::hover())
            .on_hover_text(message);
        return;
    }

    paint_dashed_rounded_rect(ui, graphic_rect);
    ui.painter().text(
        graphic_rect.center() - egui::vec2(0.0, 4.0),
        egui::Align2::CENTER_CENTER,
        "GRAPHISME FUTUR",
        egui::FontId::proportional(5.0),
        PINK,
    );
    ui.painter().text(
        graphic_rect.center() + egui::vec2(0.0, 5.0),
        egui::Align2::CENTER_CENTER,
        "espace réservé sous le compteur",
        egui::FontId::proportional(4.5),
        MUTED,
    );
    ui.interact(
        graphic_rect,
        Id::new("future_graphic_placeholder"),
        Sense::hover(),
    )
    .on_hover_text(format!("Graphisme actif : {}", view.visual));
}

fn show_reset_confirmation(
    ui: &mut egui::Ui,
    body_rect: Rect,
    reset_in_flight: bool,
    actions: &mut MainActions,
) {
    ui.painter().text(
        body_rect.center() - egui::vec2(0.0, 9.0),
        egui::Align2::CENTER_CENTER,
        "Réinitialiser ?",
        egui::FontId::proportional(8.0),
        WHITE,
    );
    let cancel_rect = Rect::from_min_size(
        egui::pos2(body_rect.center().x - 42.0, body_rect.center().y - 2.0),
        egui::vec2(36.0, 14.0),
    );
    let confirm_rect = Rect::from_min_size(
        egui::pos2(cancel_rect.right() + 4.0, cancel_rect.top()),
        egui::vec2(44.0, 14.0),
    );
    let cancel_response = ui.interact(cancel_rect, Id::new("cancel_reset"), Sense::click());
    actions.cancel_reset = cancel_response.clicked();
    paint_text_button(
        ui,
        cancel_rect,
        &cancel_response,
        "Annuler",
        CANCEL_BUTTON_STYLE,
    );

    let confirm_sense = if reset_in_flight {
        Sense::hover()
    } else {
        Sense::click()
    };
    let confirm_response = ui.interact(confirm_rect, Id::new("confirm_reset"), confirm_sense);
    actions.confirm_reset = !reset_in_flight && confirm_response.clicked();
    let confirm_style = if reset_in_flight {
        ButtonStyle {
            fill: RESET_DARK,
            ..CONFIRM_BUTTON_STYLE
        }
    } else {
        CONFIRM_BUTTON_STYLE
    };
    paint_text_button(
        ui,
        confirm_rect,
        &confirm_response,
        "Confirmer",
        confirm_style,
    );
    if reset_in_flight {
        ui.painter().text(
            egui::pos2(body_rect.center().x, confirm_rect.bottom() + 5.0),
            egui::Align2::CENTER_CENTER,
            "…",
            egui::FontId::proportional(6.0),
            LIPS,
        );
    }
}

fn show_options_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    panel_animation: f32,
    always_on_top: &mut bool,
) -> OptionsActions {
    let mut actions = OptionsActions::default();
    if panel_rect.height() < 24.0 {
        return actions;
    }
    ui.set_clip_rect(panel_rect);
    let content_offset = (1.0 - panel_animation) * 6.0;
    let origin = panel_rect.min + egui::vec2(0.0, content_offset);
    let header_rect = Rect::from_min_size(origin, egui::vec2(panel_rect.width(), 17.0));
    let close_rect = Rect::from_min_size(
        egui::pos2(header_rect.right() - 16.0, header_rect.top() + 2.0),
        egui::vec2(12.5, 12.5),
    );
    let drag_rect = Rect::from_min_size(
        header_rect.min + egui::vec2(4.0, 0.0),
        egui::vec2(
            (close_rect.left() - header_rect.left() - 6.0).max(0.0),
            17.0,
        ),
    );

    let can_drag = !panel_is_animating(panel_animation);
    let drag_response = ui
        .interact(
            drag_rect,
            Id::new("options_drag_zone"),
            panel_drag_sense(panel_animation),
        )
        .on_hover_text("Glisser pour déplacer tout le bloc");
    if can_drag && drag_response.hovered() {
        ui.output_mut(|output| output.cursor_icon = CursorIcon::Grab);
    }
    if can_drag && drag_response.is_pointer_button_down_on() {
        ui.output_mut(|output| output.cursor_icon = CursorIcon::Grabbing);
    }
    actions.start_drag = drag_response.drag_started();
    paint_drag_dots(
        ui.painter(),
        egui::pos2(drag_rect.left() + 2.0, drag_rect.center().y),
        PINK,
    );
    ui.painter().text(
        egui::pos2(drag_rect.left() + 7.0, drag_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Options",
        egui::FontId::proportional(6.0),
        HAIR,
    );
    ui.painter().text(
        egui::pos2(drag_rect.right() - 2.0, drag_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "ATTACHÉ",
        egui::FontId::proportional(4.0),
        GREEN,
    );

    let close_response = ui
        .interact(
            close_rect,
            Id::new("close_attached_options"),
            Sense::click(),
        )
        .on_hover_text("Fermer le panneau");
    actions.close = close_response.clicked();
    let close_color = if close_response.hovered() {
        HAIR
    } else {
        MUTED
    };
    ui.painter().line_segment(
        [
            close_rect.min + egui::vec2(3.0, 3.0),
            close_rect.max - egui::vec2(3.0, 3.0),
        ],
        Stroke::new(1.0_f32, close_color),
    );
    ui.painter().line_segment(
        [
            egui::pos2(close_rect.right() - 3.0, close_rect.top() + 3.0),
            egui::pos2(close_rect.left() + 3.0, close_rect.bottom() - 3.0),
        ],
        Stroke::new(1.0_f32, close_color),
    );
    ui.painter().line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(0.6_f32, BORDER),
    );

    let body_x = panel_rect.left() + 6.0;
    let body_width = panel_rect.width() - 12.0;
    let row_rect = Rect::from_min_size(
        egui::pos2(body_x, header_rect.bottom() + 5.0),
        egui::vec2(body_width, 19.0),
    );
    ui.painter().text(
        egui::pos2(row_rect.left(), row_rect.top() + 4.0),
        egui::Align2::LEFT_CENTER,
        "Toujours au-dessus",
        egui::FontId::proportional(6.0),
        WHITE,
    );
    ui.painter().text(
        egui::pos2(row_rect.left(), row_rect.top() + 12.0),
        egui::Align2::LEFT_CENTER,
        "Défaut signalé · à corriger",
        egui::FontId::proportional(4.5),
        AMBER,
    );
    let switch_rect = Rect::from_min_size(
        egui::pos2(row_rect.right() - 19.0, row_rect.center().y - 5.5),
        egui::vec2(19.0, 11.0),
    );
    let switch_response = ui.interact(switch_rect, Id::new("always_on_top_switch"), Sense::click());
    if switch_response.clicked() {
        *always_on_top = !*always_on_top;
    }
    let switch_animation = ui.ctx().animate_bool_with_time(
        Id::new("always_on_top_switch_animation"),
        *always_on_top,
        0.16,
    );
    paint_switch(ui, switch_rect, *always_on_top, switch_animation);

    let note_rect = Rect::from_min_size(
        egui::pos2(body_x, row_rect.bottom() + 3.5),
        egui::vec2(body_width, 18.0),
    );
    ui.painter().rect(
        note_rect,
        Rounding::same(3.5),
        AMBER_DARK,
        Stroke::new(0.6_f32, AMBER),
    );
    ui.painter().text(
        note_rect.min + egui::vec2(3.5, 4.0),
        egui::Align2::LEFT_CENTER,
        "Commande système inchangée.",
        egui::FontId::proportional(4.5),
        SKIN,
    );
    ui.painter().text(
        note_rect.min + egui::vec2(3.5, 11.5),
        egui::Align2::LEFT_CENTER,
        "Défaut à corriger et tester.",
        egui::FontId::proportional(4.5),
        AMBER,
    );

    let separator_y = note_rect.bottom() + 3.5;
    ui.painter().line_segment(
        [
            egui::pos2(body_x, separator_y),
            egui::pos2(body_x + body_width, separator_y),
        ],
        Stroke::new(0.6_f32, BORDER),
    );
    let drag_note_y = separator_y + 5.0;
    paint_drag_dots(
        ui.painter(),
        egui::pos2(body_x + 2.0, drag_note_y + 3.0),
        PINK,
    );
    ui.painter().text(
        egui::pos2(body_x + 8.0, drag_note_y),
        egui::Align2::LEFT_TOP,
        "Glisser iWD ou cette barre",
        egui::FontId::proportional(5.0),
        SKIN,
    );
    ui.painter().text(
        egui::pos2(body_x + 8.0, drag_note_y + 7.0),
        egui::Align2::LEFT_TOP,
        "déplace tout le bloc.",
        egui::FontId::proportional(5.0),
        WHITE,
    );
    ui.painter().text(
        egui::pos2(body_x, panel_rect.bottom() - 4.0),
        egui::Align2::LEFT_BOTTOM,
        "Extension · 168 × 112 points",
        egui::FontId::proportional(4.0),
        MUTED,
    );
    actions
}

fn paint_interface_background(
    ui: &mut egui::Ui,
    full_rect: Rect,
    main_rect: Rect,
    panel_height: f32,
) {
    let painter = ui.painter();
    painter.rect(
        full_rect,
        Rounding::same(CORNER_RADIUS),
        NAVY,
        Stroke::new(1.0_f32, PINK),
    );
    if panel_height <= 1.0 {
        return;
    }
    let inner_panel = Rect::from_min_size(
        full_rect.min + egui::vec2(1.0, 1.0),
        egui::vec2(
            (full_rect.width() - 2.0).max(0.0),
            (panel_height - 1.0).max(0.0),
        ),
    );
    painter.rect(
        inner_panel,
        Rounding {
            nw: CORNER_RADIUS - 1.0,
            ne: CORNER_RADIUS - 1.0,
            sw: 0.0,
            se: 0.0,
        },
        PANEL,
        Stroke::NONE,
    );
    painter.line_segment(
        [
            egui::pos2(main_rect.left() + 1.0, main_rect.top()),
            egui::pos2(main_rect.right() - 1.0, main_rect.top()),
        ],
        Stroke::new(1.0_f32, SEAM),
    );
}

fn paint_text_button(
    ui: &mut egui::Ui,
    rect: Rect,
    response: &egui::Response,
    label: &str,
    style: ButtonStyle,
) {
    let fill = if response.hovered() {
        style.hover_fill
    } else {
        style.fill
    };
    ui.painter().rect(
        rect,
        Rounding::same(3.0),
        fill,
        Stroke::new(1.0_f32, style.border),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(style.font_size),
        style.text,
    );
}

fn paint_gear_button(
    ui: &mut egui::Ui,
    rect: Rect,
    response: &egui::Response,
    panel_animation: f32,
) {
    let active = panel_animation > 0.001 || response.hovered();
    let fill = if panel_animation > 0.001 {
        PINK_DARK
    } else {
        PANEL
    };
    let foreground = if active { PINK } else { HAIR };
    let border = if active { PINK } else { BORDER };
    ui.painter().rect(
        rect,
        Rounding::same(3.0),
        fill,
        Stroke::new(1.0_f32, border),
    );
    paint_gear(
        ui.painter(),
        rect.center(),
        5.2,
        foreground,
        fill,
        gear_angle(panel_animation),
    );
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

fn paint_switch(ui: &mut egui::Ui, rect: Rect, checked: bool, animation: f32) {
    let fill = if checked { PINK_DARK } else { TOGGLE_OFF };
    let border = if checked { PINK } else { BORDER };
    ui.painter().rect(
        rect,
        Rounding::same(rect.height() / 2.0),
        fill,
        Stroke::new(1.0_f32, border),
    );
    let radius = (rect.height() - 4.0) / 2.0;
    let left_x = rect.left() + 2.0 + radius;
    let right_x = rect.right() - 2.0 - radius;
    let knob_x = left_x + (right_x - left_x) * animation;
    ui.painter().circle_filled(
        egui::pos2(knob_x, rect.center().y),
        radius,
        if checked { PINK } else { MUTED },
    );
}

fn paint_drag_dots(painter: &egui::Painter, center: Pos2, color: Color32) {
    for x_offset in [-1.5, 1.5] {
        for y_offset in [-3.0, 0.0, 3.0] {
            painter.circle_filled(center + egui::vec2(x_offset, y_offset), 0.55, color);
        }
    }
}

fn paint_dashed_rounded_rect(ui: &mut egui::Ui, rect: Rect) {
    let painter = ui.painter();
    let radius = 3.5;
    painter.rect(
        rect,
        Rounding::same(radius),
        SEAMS,
        Stroke::new(0.4_f32, SEAM),
    );
    let stroke = Stroke::new(0.7_f32, PINK);
    let mut shapes = Vec::new();
    egui::Shape::dashed_line_many(
        &[
            egui::pos2(rect.left() + radius, rect.top()),
            egui::pos2(rect.right() - radius, rect.top()),
        ],
        stroke,
        2.0,
        1.5,
        &mut shapes,
    );
    egui::Shape::dashed_line_many(
        &[
            egui::pos2(rect.right(), rect.top() + radius),
            egui::pos2(rect.right(), rect.bottom() - radius),
        ],
        stroke,
        2.0,
        1.5,
        &mut shapes,
    );
    egui::Shape::dashed_line_many(
        &[
            egui::pos2(rect.right() - radius, rect.bottom()),
            egui::pos2(rect.left() + radius, rect.bottom()),
        ],
        stroke,
        2.0,
        1.5,
        &mut shapes,
    );
    egui::Shape::dashed_line_many(
        &[
            egui::pos2(rect.left(), rect.bottom() - radius),
            egui::pos2(rect.left(), rect.top() + radius),
        ],
        stroke,
        2.0,
        1.5,
        &mut shapes,
    );
    for shape in shapes {
        painter.add(shape);
    }
}

fn viewport_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.input(|input| input.viewport().outer_rect.or(input.viewport().inner_rect))
}

fn interface_rects(origin: Pos2, panel_height: f32) -> (Rect, Rect, Rect) {
    let panel_height = panel_height.clamp(0.0, OPTIONS_HEIGHT);
    let full_rect = Rect::from_min_size(
        origin,
        egui::vec2(WIDGET_WIDTH, WIDGET_HEIGHT + panel_height),
    );
    let panel_rect = Rect::from_min_size(origin, egui::vec2(WIDGET_WIDTH, panel_height));
    let main_rect = Rect::from_min_size(
        origin + egui::vec2(0.0, panel_height),
        egui::vec2(WIDGET_WIDTH, WIDGET_HEIGHT),
    );
    (full_rect, panel_rect, main_rect)
}

fn main_top_from_viewport(viewport_top: f32, applied_panel_height: f32) -> f32 {
    viewport_top + applied_panel_height
}

fn viewport_top_for_main(main_top: f32, panel_height: f32) -> f32 {
    main_top - panel_height
}

fn panel_is_animating(value: f32) -> bool {
    value > 0.0 && value < 1.0
}

fn panel_drag_sense(value: f32) -> Sense {
    if panel_is_animating(value) {
        Sense::hover()
    } else {
        Sense::drag()
    }
}

fn smoothstep(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

fn gear_angle(panel_animation: f32) -> f32 {
    panel_animation * GEAR_OPEN_ANGLE_DEGREES * std::f32::consts::PI / 180.0
}

fn polar(center: Pos2, radius: f32, angle: f32) -> Pos2 {
    center + Vec2::new(radius * angle.cos(), radius * angle.sin())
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

fn window_level(always_on_top: bool) -> WindowLevel {
    if always_on_top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }
}

fn lock_shared(shared: &Arc<Mutex<SharedState>>) -> MutexGuard<'_, SharedState> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_match_the_validated_mockup() {
        assert_eq!(WIDGET_WIDTH, 168.0);
        assert_eq!(WIDGET_WIDTH, 252.0 * 2.0 / 3.0);
        assert_eq!(WIDGET_HEIGHT, (72.0_f32 * 1.33).round());
        assert_eq!(WIDGET_HEIGHT, 96.0);
        assert_eq!(OPTIONS_HEIGHT, 112.0);
        assert_eq!(OPEN_HEIGHT, 208.0);
    }

    #[test]
    fn closed_layout_contains_only_the_main_window() {
        let (full, panel, main) = interface_rects(egui::pos2(500.0, 400.0), 0.0);
        assert_eq!(full, main);
        assert_eq!(full.width(), WIDGET_WIDTH);
        assert_eq!(full.height(), WIDGET_HEIGHT);
        assert_eq!(panel.height(), 0.0);
    }

    #[test]
    fn open_layout_is_attached_above_with_the_same_width() {
        let (full, panel, main) = interface_rects(egui::pos2(500.0, 288.0), OPTIONS_HEIGHT);
        assert_eq!(full.height(), OPEN_HEIGHT);
        assert_eq!(panel.width(), main.width());
        assert_eq!(panel.bottom(), main.top());
        assert_eq!(main.height(), WIDGET_HEIGHT);
        assert_eq!(full.bottom(), main.bottom());
    }

    #[test]
    fn viewport_animation_preserves_the_main_anchor() {
        let main_top = main_top_from_viewport(344.0, 56.0);
        assert_eq!(main_top, 400.0);
        assert_eq!(viewport_top_for_main(main_top, OPTIONS_HEIGHT), 288.0);
        assert_eq!(viewport_top_for_main(main_top, 0.0), 400.0);
    }

    #[test]
    fn animation_and_gear_rotation_have_soft_endpoints() {
        assert_eq!(smoothstep(0.0), 0.0);
        assert_eq!(smoothstep(0.5), 0.5);
        assert_eq!(smoothstep(1.0), 1.0);
        assert!(!panel_is_animating(0.0));
        assert!(panel_is_animating(0.5));
        assert!(!panel_is_animating(1.0));
        assert_eq!(gear_angle(0.0), 0.0);
        assert!((gear_angle(1.0) - 35.0_f32.to_radians()).abs() < 0.000_001);
    }

    #[test]
    fn totals_use_french_thousands_groups() {
        assert_eq!(format_total(0), "0");
        assert_eq!(format_total(12_847), "12\u{202f}847");
        assert_eq!(format_total(1_000_000), "1\u{202f}000\u{202f}000");
    }

    #[test]
    fn reset_uses_emergency_colors() {
        assert_eq!(RESET_BUTTON_STYLE.fill, Color32::from_rgb(200, 40, 60));
        assert_eq!(RESET_BUTTON_STYLE.border, Color32::from_rgb(255, 126, 146));
        assert_eq!(RESET_BUTTON_STYLE.text, WHITE);
    }

    #[test]
    fn always_on_top_maps_to_the_native_window_level() {
        assert_eq!(window_level(true), WindowLevel::AlwaysOnTop);
        assert_eq!(window_level(false), WindowLevel::Normal);
    }
}

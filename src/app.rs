use crate::{
    audio::{AudioPlayer, DisabledAudio},
    capture::CaptureHandle,
    core::{visual_index, visual_name, SharedState},
    message::{AppEvent, SaveCommand},
    saver::SaverHandle,
};
use eframe::egui::{
    self, Color32, CursorIcon, RichText, Sense, ViewportBuilder, ViewportClass,
    ViewportCommand, ViewportId,
};
use eframe::egui::viewport::WindowLevel;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, TryRecvError},
    Arc, Mutex, MutexGuard,
};

pub const WIDGET_WIDTH: f32 = 168.0;
pub const WIDGET_HEIGHT: f32 = 72.0;
pub const SCREEN_MARGIN: f32 = 16.0;

const OPTIONS_WIDTH: f32 = 220.0;
const OPTIONS_HEIGHT: f32 = 140.0;
const HEADER_HEIGHT: f32 = 16.0;
const DRAG_WIDTH: f32 = 82.0;

const PINK: Color32 = Color32::from_rgb(240, 46, 145);
const NAVY: Color32 = Color32::from_rgb(17, 28, 56);
const SEAMS: Color32 = Color32::from_rgb(8, 15, 34);
const WHITE: Color32 = Color32::WHITE;
const HAIR: Color32 = Color32::from_rgb(246, 198, 220);
const LIPS: Color32 = Color32::from_rgb(200, 141, 159);
const ERROR: Color32 = Color32::from_rgb(255, 110, 130);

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
                    Err(error) => self.status = Some(format!("Reset impossible : {error}")),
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
            ctx.send_viewport_cmd(egui::viewport::ViewportCommand::OuterPosition(position));
        }
        self.positioned = true;
    }

    fn show_main(&mut self, ctx: &egui::Context) {
        let total = self.total;
        let status = self.status.clone().or_else(|| self.capture_error.clone());
        let warning = self.warning.clone();
        debug_assert_eq!(self.visual_index, visual_index(total));
        let visual = visual_name(total);

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(NAVY).inner_margin(4.0))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    let (drag_rect, drag_response) = ui.allocate_exact_size(
                        egui::vec2(DRAG_WIDTH, HEADER_HEIGHT),
                        Sense::drag(),
                    );
                    ui.painter().text(
                        drag_rect.left_center() + egui::vec2(2.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        "iWD",
                        egui::FontId::proportional(12.0),
                        PINK,
                    );
                    let drag_response =
                        drag_response.on_hover_text("Glisser pour déplacer la fenêtre");
                    if drag_response.hovered() {
                        ui.output_mut(|output| output.cursor_icon = CursorIcon::Grab);
                    }
                    if drag_response.drag_started() {
                        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if drag_response.is_pointer_button_down_on() {
                        ui.output_mut(|output| output.cursor_icon = CursorIcon::Grabbing);
                    }
                    if ui
                        .small_button("⚙")
                        .on_hover_text("Options")
                        .clicked()
                    {
                        self.show_options = !self.show_options;
                    }
                    if ui.small_button("Reset").clicked() {
                        self.request_reset();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("CLICS").size(8.0).color(LIPS));
                    ui.label(
                        RichText::new(total.to_string())
                            .size(22.0)
                            .strong()
                            .monospace()
                            .color(WHITE),
                    );
                });
                if let Some(message) = status {
                    ui.label(
                        RichText::new(shorten(&message, 30))
                            .size(7.0)
                            .color(ERROR),
                    )
                    .on_hover_text(message);
                } else if let Some(message) = warning {
                    ui.label(
                        RichText::new(shorten(&message, 30))
                            .size(7.0)
                            .color(HAIR),
                    )
                    .on_hover_text(message);
                } else {
                    egui::Frame::none()
                        .fill(SEAMS)
                        .stroke(egui::Stroke::new(1.0_f32, PINK))
                        .rounding(3.0)
                        .inner_margin(2.0)
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("iWD PROVISOIRE")
                                        .size(7.0)
                                        .strong()
                                        .color(PINK),
                                );
                            });
                        })
                        .response
                        .on_hover_text(format!("Graphisme actif : {visual}"));
                }
            });
    }

    fn show_reset(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(NAVY).inner_margin(6.0))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Réinitialiser ?")
                            .size(12.0)
                            .strong()
                            .color(WHITE),
                    );
                    ui.horizontal(|ui| {
                        if ui.small_button("Annuler").clicked() {
                            self.cancel_reset();
                        }
                        if ui
                            .add_enabled(
                                !self.reset_in_flight,
                                egui::Button::new("Confirmer").small(),
                            )
                            .clicked()
                        {
                            self.confirm_reset();
                        }
                    });
                    if self.reset_in_flight {
                        ui.label(RichText::new("…").size(8.0).color(LIPS));
                    }
                });
            });
    }

    fn show_options(&mut self, ctx: &egui::Context) {
        if !self.show_options {
            return;
        }

        let options_id = ViewportId::from_hash_of("iwd-options");
        let main_rect = ctx.input(|input| {
            input
                .viewport()
                .outer_rect
                .or(input.viewport().inner_rect)
        });
        let mut builder = ViewportBuilder::default()
            .with_title("Options iWD")
            .with_inner_size([OPTIONS_WIDTH, OPTIONS_HEIGHT])
            .with_min_inner_size([OPTIONS_WIDTH, OPTIONS_HEIGHT])
            .with_max_inner_size([OPTIONS_WIDTH, OPTIONS_HEIGHT])
            .with_resizable(false)
            .with_decorations(false)
            .with_window_level(window_level(self.always_on_top));
        if let Some(main_rect) = main_rect {
            builder = builder.with_position(options_position(main_rect));
        }

        let mut always_on_top = self.always_on_top;
        let mut close = false;
        let native = ctx.show_viewport_immediate(
            options_id,
            builder,
            |options_ctx, class| {
                let native = class != ViewportClass::Embedded;
                if native && options_ctx.input(|input| input.viewport().close_requested()) {
                    close = true;
                }
                if class == ViewportClass::Embedded {
                    egui::Window::new("Options")
                        .collapsible(false)
                        .resizable(false)
                        .default_size([160.0, 64.0])
                        .show(options_ctx, |ui| {
                            embedded_options_content(ui, &mut always_on_top, &mut close);
                        });
                } else {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::none().fill(NAVY).inner_margin(8.0))
                        .show(options_ctx, |ui| {
                            options_content(ui, &mut always_on_top, &mut close);
                        });
                }
                native
            },
        );

        if always_on_top != self.always_on_top {
            self.always_on_top = always_on_top;
            let command = ViewportCommand::WindowLevel(window_level(always_on_top));
            ctx.send_viewport_cmd_to(ViewportId::ROOT, command.clone());
            if native {
                ctx.send_viewport_cmd_to(options_id, command);
            }
        }
        if close {
            self.show_options = false;
        }
    }
}

impl eframe::App for ClickerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
        self.position_once(ctx);
        if self.confirm_reset {
            self.show_reset(ctx);
        } else {
            self.show_main(ctx);
            self.show_options(ctx);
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

fn embedded_options_content(ui: &mut egui::Ui, always_on_top: &mut bool, close: &mut bool) {
    ui.horizontal(|ui| {
        ui.checkbox(always_on_top, RichText::new("Au-dessus").color(WHITE));
        if ui.small_button("Fermer").clicked() {
            *close = true;
        }
    });
}

fn options_content(ui: &mut egui::Ui, always_on_top: &mut bool, close: &mut bool) {
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("Options").size(14.0).strong().color(WHITE));
        ui.checkbox(
            always_on_top,
            RichText::new("Toujours au-dessus").color(WHITE),
        );
        ui.label(
            RichText::new("Session en cours. Effet dépendant du système et du jeu.")
                .size(8.0)
                .color(LIPS),
        );
        ui.label(
            RichText::new("Glisser « iWD » pour déplacer.")
                .size(8.0)
                .color(HAIR),
        );
        if ui.small_button("Fermer").clicked() {
            *close = true;
        }
    });
}

fn options_position(main: egui::Rect) -> egui::Pos2 {
    let y = if main.top() >= OPTIONS_HEIGHT {
        main.top() - OPTIONS_HEIGHT
    } else {
        main.bottom()
    };
    egui::pos2(main.right() - OPTIONS_WIDTH, y)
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
    fn compact_dimensions_match_the_review() {
        assert_eq!(WIDGET_WIDTH, 168.0);
        assert_eq!(WIDGET_HEIGHT, 72.0);
        assert_eq!(WIDGET_WIDTH, 252.0 * 2.0 / 3.0);
        assert_eq!(WIDGET_HEIGHT, 144.0 / 2.0);
    }

    #[test]
    fn options_are_attached_above_when_space_allows() {
        let main = egui::Rect::from_min_size(
            egui::pos2(500.0, 400.0),
            egui::vec2(WIDGET_WIDTH, WIDGET_HEIGHT),
        );
        let options = options_position(main);
        assert_eq!(options.x + OPTIONS_WIDTH, main.right());
        assert_eq!(options.y + OPTIONS_HEIGHT, main.top());
    }

    #[test]
    fn options_fall_below_when_there_is_no_room_above() {
        let main = egui::Rect::from_min_size(
            egui::pos2(500.0, 20.0),
            egui::vec2(WIDGET_WIDTH, WIDGET_HEIGHT),
        );
        let options = options_position(main);
        assert_eq!(options.y, main.bottom());
    }

    #[test]
    fn always_on_top_maps_to_the_native_window_level() {
        assert_eq!(window_level(true), WindowLevel::AlwaysOnTop);
        assert_eq!(window_level(false), WindowLevel::Normal);
    }
}

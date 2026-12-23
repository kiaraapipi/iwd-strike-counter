use crate::{
    audio::{AudioPlayer, DisabledAudio},
    capture::CaptureHandle,
    core::{visual_index, visual_name, SharedState},
    message::{AppEvent, SaveCommand},
    saver::SaverHandle,
};
use eframe::egui::{self, Color32, RichText};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, TryRecvError},
    Arc, Mutex, MutexGuard,
};

pub const WIDGET_WIDTH: f32 = 252.0;
pub const WIDGET_HEIGHT: f32 = 144.0;
pub const SCREEN_MARGIN: f32 = 16.0;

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
            status: None,
            warning: startup_warning,
        }
    }

    fn request_reset(&mut self) {
        self.confirm_reset = true;
        self.reset_in_flight = false;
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
            .frame(egui::Frame::none().fill(NAVY).inner_margin(10.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("iWD").size(21.0).strong().color(PINK));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Reset").clicked() {
                            self.request_reset();
                        }
                    });
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("CLICS").size(11.0).color(LIPS));
                        ui.label(
                            RichText::new(total.to_string())
                                .size(32.0)
                                .strong()
                                .monospace()
                                .color(WHITE),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::none()
                            .fill(SEAMS)
                            .stroke(egui::Stroke::new(1.0_f32, PINK))
                            .rounding(8.0)
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.label(RichText::new("iWD").size(18.0).strong().color(PINK));
                                    ui.label(RichText::new("PROVISOIRE").size(8.0).color(HAIR));
                                });
                            })
                            .response
                            .on_hover_text(format!("Graphisme actif : {visual}"));
                    });
                });
                if let Some(message) = status {
                    ui.label(RichText::new(shorten(&message, 40)).size(8.0).color(ERROR));
                } else if let Some(message) = warning {
                    ui.label(RichText::new(shorten(&message, 40)).size(8.0).color(HAIR));
                }
            });
    }

    fn show_reset(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(NAVY).inner_margin(12.0))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Réinitialiser ?")
                            .size(18.0)
                            .strong()
                            .color(WHITE),
                    );
                    ui.label(
                        RichText::new("Le total sera remis à zéro.")
                            .size(11.0)
                            .color(HAIR),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Annuler").clicked() {
                            self.cancel_reset();
                        }
                        if ui
                            .add_enabled(!self.reset_in_flight, egui::Button::new("Confirmer"))
                            .clicked()
                        {
                            self.confirm_reset();
                        }
                    });
                    if self.reset_in_flight {
                        ui.label(RichText::new("Réinitialisation…").size(9.0).color(LIPS));
                    }
                });
            });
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

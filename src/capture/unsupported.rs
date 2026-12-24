use super::{CaptureHandle, CaptureStatus};
use crate::{core::SharedState, message::AppEvent};
use egui::Context;
use std::sync::{atomic::AtomicBool, mpsc::Sender, Arc, Mutex};

pub fn spawn_capture(
    _ctx: Context,
    _events: Sender<AppEvent>,
    _shared: Arc<Mutex<SharedState>>,
    _ignore_clicks: Arc<AtomicBool>,
) -> CaptureHandle {
    let mut status = CaptureStatus::default();
    status.errors.push(
        "La capture native n'est disponible que sur Linux et Windows dans ce prototype.".into(),
    );
    CaptureHandle::without_shutdown(status)
}

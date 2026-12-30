use super::{CaptureHandle, CaptureStatus};
use crate::{message::AppEvent, runtime::SharedV2};
use egui::Context;
use std::sync::{atomic::AtomicBool, mpsc::Sender, Arc};

pub fn spawn_capture(
    _ctx: Context,
    _events: Sender<AppEvent>,
    _shared: SharedV2,
    _ignore_clicks: Arc<AtomicBool>,
) -> CaptureHandle {
    let mut status = CaptureStatus {
        backend: "Backend non disponible".into(),
        ..CaptureStatus::default()
    };
    status.errors.push(
        "La capture native n'est disponible que sur Linux et Windows dans ce prototype.".into(),
    );
    CaptureHandle::without_shutdown(status)
}

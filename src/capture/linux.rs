use super::{notify_click, CaptureHandle, CaptureStatus};
use crate::{core::SharedState, message::AppEvent};
use egui::Context;
use evdev::{
    AbsoluteAxisType, Device, EventType, InputEvent, InputEventKind, Key, RelativeAxisType,
};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
        Arc, Mutex,
    },
    thread,
};

pub fn spawn_capture(
    ctx: Context,
    events: Sender<AppEvent>,
    shared: Arc<Mutex<SharedState>>,
    ignore_clicks: Arc<AtomicBool>,
) -> CaptureHandle {
    let mut status = CaptureStatus::default();
    let mut seen = HashSet::new();

    for (path, device) in evdev::enumerate() {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
        if !seen.insert(canonical) || !is_pointer(&device) {
            continue;
        }

        let device_name = device.name().unwrap_or("Périphérique sans nom").to_string();
        let display_name = format!("{device_name} ({})", path.display());
        let thread_events = events.clone();
        let thread_ctx = ctx.clone();
        let thread_path = path.clone();
        let thread_shared = Arc::clone(&shared);
        let thread_ignore_clicks = ignore_clicks.clone();
        let thread_name = format!("capture-{}", status.devices.len());
        let spawned = thread::Builder::new().name(thread_name).spawn(move || {
            run_device(
                device,
                thread_path,
                thread_events,
                thread_ctx,
                thread_shared,
                thread_ignore_clicks,
            )
        });

        match spawned {
            Ok(_detached_handle) => status.devices.push(display_name),
            Err(error) => status
                .errors
                .push(format!("{display_name} : démarrage impossible : {error}")),
        }
    }

    if status.devices.is_empty() && status.errors.is_empty() {
        status.errors.push(
            "Aucune souris accessible. Vérifiez la règle udev puis reconnectez la souris.".into(),
        );
    }

    let shutdown_ignore = Arc::clone(&ignore_clicks);
    CaptureHandle::new(status, move || {
        // Les lectures evdev peuvent rester bloquées dans le noyau. L'arrêt
        // logique empêche tout nouveau comptage pendant la fermeture.
        shutdown_ignore.store(true, Ordering::SeqCst);
    })
}

fn is_pointer(device: &Device) -> bool {
    let has_click_button = device
        .supported_keys()
        .is_some_and(|keys| keys.contains(Key::BTN_LEFT) || keys.contains(Key::BTN_RIGHT));
    let has_relative_pointer = device.supported_relative_axes().is_some_and(|axes| {
        axes.contains(RelativeAxisType::REL_X) || axes.contains(RelativeAxisType::REL_Y)
    });
    let has_absolute_pointer = device.supported_absolute_axes().is_some_and(|axes| {
        axes.contains(AbsoluteAxisType::ABS_X) || axes.contains(AbsoluteAxisType::ABS_Y)
    });
    has_click_button && (has_relative_pointer || has_absolute_pointer)
}

fn run_device(
    mut device: Device,
    path: PathBuf,
    events: Sender<AppEvent>,
    ctx: Context,
    shared: Arc<Mutex<SharedState>>,
    ignore_clicks: Arc<AtomicBool>,
) {
    loop {
        match device.fetch_events() {
            Ok(stream) => {
                for event in stream {
                    if is_click(&event)
                        && !notify_click(&ctx, &events, &shared, &ignore_clicks)
                    {
                        return;
                    }
                }
            }
            Err(error) => {
                let _ = events.send(AppEvent::CaptureStopped(format!(
                    "{} : {error}",
                    path.display()
                )));
                ctx.request_repaint();
                return;
            }
        }
    }
}

fn is_click(event: &InputEvent) -> bool {
    if event.event_type() != EventType::KEY || event.value() != 1 {
        return false;
    }
    match event.kind() {
        InputEventKind::Key(key) => key == Key::BTN_LEFT || key == Key::BTN_RIGHT,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(event_type: EventType, code: u16, value: i32) -> InputEvent {
        InputEvent::new(event_type, code, value)
    }

    fn count_clicks(events: &[InputEvent]) -> usize {
        events.iter().filter(|event| is_click(event)).count()
    }

    #[test]
    fn left_and_right_press_are_counted() {
        assert!(is_click(&event(EventType::KEY, Key::BTN_LEFT.0, 1)));
        assert!(is_click(&event(EventType::KEY, Key::BTN_RIGHT.0, 1)));
    }

    #[test]
    fn double_click_press_release_sequences_count_two_clicks() {
        for key in [Key::BTN_LEFT, Key::BTN_RIGHT] {
            let sequence = [
                event(EventType::KEY, key.0, 1),
                event(EventType::KEY, key.0, 0),
                event(EventType::KEY, key.0, 1),
                event(EventType::KEY, key.0, 0),
            ];
            assert_eq!(count_clicks(&sequence), 2);
        }
    }

    #[test]
    fn releases_and_repeats_are_ignored() {
        for value in [0, 2, -1, 3] {
            assert!(!is_click(&event(EventType::KEY, Key::BTN_LEFT.0, value)));
            assert!(!is_click(&event(EventType::KEY, Key::BTN_RIGHT.0, value)));
        }
    }

    #[test]
    fn other_buttons_keys_and_motion_are_ignored() {
        assert!(!is_click(&event(EventType::KEY, Key::BTN_MIDDLE.0, 1)));
        assert!(!is_click(&event(EventType::KEY, Key::KEY_A.0, 1)));
        assert!(!is_click(&event(
            EventType::RELATIVE,
            RelativeAxisType::REL_X.0,
            1
        )));
    }
}

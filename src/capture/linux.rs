use super::{notify_click, CaptureHandle, CaptureStatus};
use crate::{core::SharedState, message::AppEvent};
use egui::Context;
use evdev::{AttributeSetRef, Device, EventType, InputEvent, InputEventKind, Key};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
        Arc, Mutex,
    },
    thread,
};

const INPUT_DIRECTORY: &str = "/dev/input";

pub fn spawn_capture(
    ctx: Context,
    events: Sender<AppEvent>,
    shared: Arc<Mutex<SharedState>>,
    ignore_clicks: Arc<AtomicBool>,
) -> CaptureHandle {
    let mut status = CaptureStatus::default();
    let mut seen = HashSet::new();
    let mut open_errors = Vec::new();

    // evdev::enumerate() masque les erreurs d'ouverture. Énumérer nous-mêmes
    // les nœuds permet de distinguer une souris absente d'un accès refusé.
    let paths = match event_paths(Path::new(INPUT_DIRECTORY)) {
        Ok(paths) => paths,
        Err(error) => {
            status.errors.push(format!(
                "Impossible de parcourir {INPUT_DIRECTORY} : {error}"
            ));
            Vec::new()
        }
    };

    for path in paths {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
        if !seen.insert(canonical) {
            continue;
        }

        // Aucun EVIOCGRAB n'est demandé : la lecture reste passive.
        let device = match Device::open(&path) {
            Ok(device) => device,
            Err(error) => {
                let message = format!("{} : {error}", path.display());
                eprintln!("iWD Strike Counter : ouverture evdev impossible : {message}");
                open_errors.push(message);
                continue;
            }
        };
        if !is_click_source(&device) {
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
            Ok(_detached_handle) => {
                eprintln!("iWD Strike Counter : capture passive active sur {display_name}");
                status.devices.push(display_name);
            }
            Err(error) => status
                .errors
                .push(format!("{display_name} : démarrage impossible : {error}")),
        }
    }

    if status.devices.is_empty() {
        if !open_errors.is_empty() {
            status.errors.push(format!(
                "Aucune capture active. Ouvertures en échec : {}",
                open_errors.join(" ; ")
            ));
        }
        if status.errors.is_empty() {
            status.errors.push(format!(
                "Aucun nœud avec BTN_LEFT ou BTN_RIGHT détecté dans {INPUT_DIRECTORY}."
            ));
        }
        status.errors.push(
            "Vérifiez la règle udev, reconnectez la souris et rouvrez la session Plasma.".into(),
        );
    }

    let shutdown_ignore = Arc::clone(&ignore_clicks);
    CaptureHandle::new(status, move || {
        // Les lectures evdev peuvent rester bloquées dans le noyau. L'arrêt
        // logique empêche tout nouveau comptage pendant la fermeture.
        shutdown_ignore.store(true, Ordering::SeqCst);
    })
}

fn event_paths(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if is_event_path(&path) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn is_event_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("event"))
        .is_some_and(|suffix| {
            !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn is_click_source(device: &Device) -> bool {
    // Les boutons et les axes peuvent être exposés sur des nœuds différents.
    // Exiger REL_X/REL_Y ou ABS_X/ABS_Y sur le même nœud ignorait donc certaines souris.
    device.supported_keys().is_some_and(has_click_button)
}

fn has_click_button(keys: &AttributeSetRef<Key>) -> bool {
    keys.contains(Key::BTN_LEFT) || keys.contains(Key::BTN_RIGHT)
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
                    if is_click(&event) && !notify_click(&ctx, &events, &shared, &ignore_clicks) {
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
    use evdev::{AttributeSet, RelativeAxisType};

    fn event(event_type: EventType, code: u16, value: i32) -> InputEvent {
        InputEvent::new(event_type, code, value)
    }

    fn count_clicks(events: &[InputEvent]) -> usize {
        events.iter().filter(|event| is_click(event)).count()
    }

    #[test]
    fn click_buttons_are_detected_without_motion_axes() {
        let mut keys = AttributeSet::<Key>::new();
        assert!(!has_click_button(&keys));
        keys.insert(Key::KEY_A);
        assert!(!has_click_button(&keys));
        keys.insert(Key::BTN_LEFT);
        assert!(has_click_button(&keys));

        let mut right_only = AttributeSet::<Key>::new();
        right_only.insert(Key::BTN_RIGHT);
        assert!(has_click_button(&right_only));
    }

    #[test]
    fn only_numbered_event_nodes_are_enumerated() {
        assert!(is_event_path(Path::new("/dev/input/event0")));
        assert!(is_event_path(Path::new("/dev/input/event12")));
        assert!(!is_event_path(Path::new("/dev/input/event")));
        assert!(!is_event_path(Path::new("/dev/input/eventx")));
        assert!(!is_event_path(Path::new("/dev/input/mouse0")));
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

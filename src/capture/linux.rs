use super::{notify_click, CaptureHandle, CaptureStatus};
use crate::{message::AppEvent, runtime::SharedV2};
use egui::Context;
use evdev::{AttributeSetRef, Device, EventType, InputEvent, InputEventKind, Key};
use nix::{
    errno::Errno,
    fcntl::{fcntl, FcntlArg, OFlag},
    poll::{poll, PollFd, PollFlags},
    unistd::{close, pipe, write},
};
use std::{
    collections::HashSet,
    fs, io,
    os::unix::io::{AsRawFd, RawFd},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
        Arc,
    },
    thread::{self, JoinHandle},
};

const INPUT_DIRECTORY: &str = "/dev/input";

/// Propriétaire d'un descripteur brut retourné par `nix 0.23`.
/// `close` n'est jamais réessayé après EINTR : le descripteur pourrait déjà
/// avoir été réutilisé par un autre thread.
#[derive(Debug)]
struct FdGuard(RawFd);

impl FdGuard {
    fn fd(&self) -> RawFd {
        self.0
    }
}

impl Drop for FdGuard {
    fn drop(&mut self) {
        let _ = close(self.0);
    }
}

fn set_nonblocking(fd: RawFd, nonblocking: bool) -> io::Result<()> {
    let current = fcntl(fd, FcntlArg::F_GETFL)?;
    let mut flags = OFlag::from_bits_truncate(current);
    flags.set(OFlag::O_NONBLOCK, nonblocking);
    fcntl(fd, FcntlArg::F_SETFL(flags))?;
    Ok(())
}

/// Crée le signal d'arrêt qui réveillera `poll` sans timeout périodique.
fn stop_pipe() -> io::Result<(FdGuard, FdGuard)> {
    let (read_fd, write_fd) = pipe()?;
    let read = FdGuard(read_fd);
    let write = FdGuard(write_fd);
    // Une écriture bloquante pourrait figer la fermeture si le tube était plein.
    // EAGAIN signifiera alors qu'un signal est déjà en file, ce qui suffit.
    set_nonblocking(write.fd(), true)?;
    Ok((read, write))
}

fn signal_stop(writer: &FdGuard) {
    loop {
        match write(writer.fd(), &[1]) {
            Ok(1) => return,
            Ok(_) => {
                eprintln!("iWD Strike Counter : signal d'arrêt evdev incomplet");
                return;
            }
            Err(Errno::EINTR) => continue,
            // Le tube plein contient déjà un signal. EPIPE indique que le
            // thread est terminé et que sa jointure sera immédiatement possible.
            Err(Errno::EAGAIN | Errno::EPIPE) => return,
            Err(error) => {
                eprintln!("iWD Strike Counter : signal d'arrêt evdev impossible : {error}");
                return;
            }
        }
    }
}

fn wait_for_events(
    device_fd: RawFd,
    stop_fd: RawFd,
    timeout: i32,
) -> io::Result<(PollFlags, PollFlags)> {
    let mut descriptors = [
        PollFd::new(device_fd, PollFlags::POLLIN),
        PollFd::new(stop_fd, PollFlags::POLLIN),
    ];
    loop {
        match poll(&mut descriptors, timeout) {
            Ok(_) => {
                let device = descriptors[0].revents().ok_or_else(|| {
                    io::Error::other("drapeaux poll evdev inconnus")
                })?;
                let stop = descriptors[1].revents().ok_or_else(|| {
                    io::Error::other("drapeaux poll du signal d'arrêt inconnus")
                })?;
                return Ok((device, stop));
            }
            Err(Errno::EINTR) => continue,
            Err(error) => return Err(error.into()),
        }
    }
}

pub fn spawn_capture(
    ctx: Context,
    events: Sender<AppEvent>,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
) -> CaptureHandle {
    let mut status = CaptureStatus::default();
    let mut seen = HashSet::new();
    let mut open_errors = Vec::new();
    let mut threads: Vec<JoinHandle<()>> = Vec::new();
    let mut stop_writers = Vec::new();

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
        if let Err(error) = set_nonblocking(device.as_raw_fd(), true) {
            status.errors.push(format!(
                "{display_name} : mode non bloquant impossible : {error}"
            ));
            continue;
        }
        let (stop_read, stop_write) = match stop_pipe() {
            Ok(pipe) => pipe,
            Err(error) => {
                status.errors.push(format!(
                    "{display_name} : signal d'arrêt impossible : {error}"
                ));
                continue;
            }
        };

        let thread_events = events.clone();
        let thread_ctx = ctx.clone();
        let thread_path = path.clone();
        let thread_shared = shared.clone();
        let thread_ignore_clicks = ignore_clicks.clone();
        let thread_name = format!("capture-{}", threads.len());
        let spawned = thread::Builder::new().name(thread_name).spawn(move || {
            run_device(
                device,
                thread_path,
                thread_events,
                thread_ctx,
                thread_shared,
                thread_ignore_clicks,
                stop_read,
            )
        });

        match spawned {
            Ok(thread) => {
                threads.push(thread);
                stop_writers.push(stop_write);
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
        // Bloquer tous les comptages avant de réveiller tous les threads, puis
        // les joindre seulement après avoir envoyé tous les signaux.
        shutdown_ignore.store(true, Ordering::SeqCst);
        for writer in &stop_writers {
            signal_stop(writer);
        }
        for thread in threads {
            if thread.join().is_err() {
                eprintln!("iWD Strike Counter : un thread de capture evdev a paniqué");
            }
        }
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

fn report_stopped(events: &Sender<AppEvent>, ctx: &Context, path: &Path, error: String) {
    let _ = events.send(AppEvent::CaptureStopped(format!(
        "{} : {error}",
        path.display()
    )));
    ctx.request_repaint();
}

fn run_device(
    mut device: Device,
    path: PathBuf,
    events: Sender<AppEvent>,
    ctx: Context,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
    stop_read: FdGuard,
) {
    let device_fd = device.as_raw_fd();
    let stop_fd = stop_read.fd();
    loop {
        if ignore_clicks.load(Ordering::SeqCst) {
            return;
        }

        // Attente bloquante purement événementielle : le descripteur evdev et
        // le tube d'arrêt réveillent ce thread, sans scrutation périodique.
        let (device_events, stop_events) =
            match wait_for_events(device_fd, stop_fd, -1) {
                Ok(events) => events,
                Err(error) => {
                    if !ignore_clicks.load(Ordering::SeqCst) {
                        report_stopped(&events, &ctx, &path, error.to_string());
                    }
                    return;
                }
            };
        if ignore_clicks.load(Ordering::SeqCst) || !stop_events.is_empty() {
            return;
        }

        let terminal = device_events.intersects(
            PollFlags::POLLERR | PollFlags::POLLHUP | PollFlags::POLLNVAL,
        );
        if device_events.contains(PollFlags::POLLIN) {
            match device.fetch_events() {
                Ok(stream) => {
                    for event in stream {
                        if ignore_clicks.load(Ordering::SeqCst) {
                            return;
                        }
                        if is_click(&event)
                            && !notify_click(&ctx, &events, &shared, &ignore_clicks)
                        {
                            return;
                        }
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) => {
                    if !ignore_clicks.load(Ordering::SeqCst) {
                        report_stopped(&events, &ctx, &path, error.to_string());
                    }
                    return;
                }
            }
        }

        if terminal {
            if !ignore_clicks.load(Ordering::SeqCst) {
                report_stopped(
                    &events,
                    &ctx,
                    &path,
                    format!("événements poll inattendus : {device_events:?}"),
                );
            }
            return;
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
    fn nonblocking_flag_is_reversible_and_preserves_other_flags() {
        let (read, _write) = stop_pipe().unwrap();
        let before = fcntl(read.fd(), FcntlArg::F_GETFL).unwrap();

        set_nonblocking(read.fd(), true).unwrap();
        let enabled = fcntl(read.fd(), FcntlArg::F_GETFL).unwrap();
        assert!(OFlag::from_bits_truncate(enabled).contains(OFlag::O_NONBLOCK));
        assert_eq!(
            enabled & !OFlag::O_NONBLOCK.bits(),
            before & !OFlag::O_NONBLOCK.bits()
        );

        set_nonblocking(read.fd(), false).unwrap();
        assert_eq!(fcntl(read.fd(), FcntlArg::F_GETFL).unwrap(), before);
    }

    #[test]
    fn stop_pipe_wakes_event_wait_without_periodic_polling() {
        let (device_read, _device_write) = stop_pipe().unwrap();
        let (stop_read, stop_write) = stop_pipe().unwrap();
        let waiter = thread::spawn(move || {
            wait_for_events(device_read.fd(), stop_read.fd(), 1_000)
        });

        signal_stop(&stop_write);
        let (device_events, stop_events) = waiter.join().unwrap().unwrap();
        assert!(device_events.is_empty());
        assert!(stop_events.contains(PollFlags::POLLIN));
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

use super::{
    notify_click, shared_capture_status, update_capture_status, CaptureCommand, CaptureHandle,
    CaptureStatus, SharedCaptureStatus,
};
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
    collections::{HashMap, HashSet},
    fs, io,
    os::unix::io::{AsRawFd, RawFd},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const INPUT_DIRECTORY: &str = "/dev/input";
const SCAN_INTERVAL: Duration = Duration::from_secs(2);
const COMMAND_POLL_MILLIS: i32 = 500;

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

struct ActiveDevice {
    device: Device,
    display_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClickSourceClassification {
    Candidate,
    Excluded,
    Unknown,
}

const FIRST_BUTTON_CODE: u16 = 0x100;
const POINTER_PROPERTIES: [&str; 3] = [
    "ID_INPUT_MOUSE",
    "ID_INPUT_TOUCHPAD",
    "ID_INPUT_POINTINGSTICK",
];

/// Classe le nœud avant de l'ouvrir. Une exclusion udev ou sysfs l'emporte ;
/// sans exclusion, une source candidate dans l'une des deux bases suffit. Si
/// les deux sont indisponibles, l'ouverture evdev effectuera le contrôle final.
fn classify_click_source(path: &Path) -> ClickSourceClassification {
    let udev = read_udev_properties(path)
        .ok()
        .and_then(|properties| classification_from_udev(&properties));
    let sysfs = read_sysfs_key_bitmap(path)
        .ok()
        .and_then(|bitmap| classification_from_key_bitmap(&bitmap));
    merge_click_source_classifications(udev, sysfs)
}

fn merge_click_source_classifications(
    udev: Option<ClickSourceClassification>,
    sysfs: Option<ClickSourceClassification>,
) -> ClickSourceClassification {
    use ClickSourceClassification::{Candidate, Excluded, Unknown};

    match (udev, sysfs) {
        (Some(Excluded), _) | (_, Some(Excluded)) => Excluded,
        (Some(Candidate), _) | (_, Some(Candidate)) => Candidate,
        _ => Unknown,
    }
}

fn event_name(path: &Path) -> io::Result<&str> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("nœud evdev sans nom : {}", path.display()),
            )
        })?;
    if !is_event_path(path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("nœud evdev invalide : {}", path.display()),
        ));
    }
    Ok(name)
}

fn udev_character_id(dev: &str) -> Option<String> {
    let (major, minor) = dev.trim().split_once(':')?;
    let major = major.parse::<u32>().ok()?;
    let minor = minor.parse::<u32>().ok()?;
    Some(format!("c{major}:{minor}"))
}

fn read_udev_properties(path: &Path) -> io::Result<HashMap<String, String>> {
    let name = event_name(path)?;
    let dev = Path::new("/sys/class/input").join(name).join("dev");
    let primary = fs::read_to_string(dev)
        .ok()
        .and_then(|value| udev_character_id(&value));
    let legacy = format!("+input:{name}");
    read_udev_record(primary.as_deref(), &legacy, |id| {
        fs::read_to_string(Path::new("/run/udev/data").join(id)).or_else(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                fs::read_to_string(Path::new("/var/run/udev/data").join(id))
            } else {
                Err(error)
            }
        })
    })
}

fn read_udev_record(
    primary: Option<&str>,
    legacy: &str,
    mut read: impl FnMut(&str) -> io::Result<String>,
) -> io::Result<HashMap<String, String>> {
    if let Some(id) = primary {
        match read(id) {
            Ok(content) => return Ok(parse_udev_properties(&content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    read(legacy).map(|content| parse_udev_properties(&content))
}

fn parse_udev_properties(content: &str) -> HashMap<String, String> {
    content
        .lines()
        .filter_map(|line| line.strip_prefix("E:"))
        .filter_map(|entry| entry.split_once('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn classification_from_udev(
    properties: &HashMap<String, String>,
) -> Option<ClickSourceClassification> {
    let keyboard = properties
        .get("ID_INPUT_KEYBOARD")
        .is_some_and(|value| value == "1");
    let pointer = POINTER_PROPERTIES
        .iter()
        .any(|key| properties.get(*key).is_some_and(|value| value == "1"));

    if pointer {
        Some(if keyboard {
            ClickSourceClassification::Excluded
        } else {
            ClickSourceClassification::Candidate
        })
    } else if keyboard {
        Some(ClickSourceClassification::Excluded)
    } else {
        None
    }
}

fn sysfs_key_bitmap_path(path: &Path) -> io::Result<PathBuf> {
    let root = Path::new("/sys/class/input").join(event_name(path)?);
    Ok(root.join("device").join("capabilities/key"))
}

fn read_sysfs_key_bitmap(path: &Path) -> io::Result<String> {
    fs::read_to_string(sysfs_key_bitmap_path(path)?)
}

/// Les capabilities sysfs sont des groupes hexadécimaux de 64 bits, du plus
/// significatif au moins significatif, avec les zéros de tête omis. Le repli
/// exclut tout nœud exposant aussi des touches hors plage BTN_*, afin de ne pas
/// transformer un clavier mixte en source.
fn classification_from_key_bitmap(bitmap: &str) -> Option<ClickSourceClassification> {
    let words = parse_hex_bitmap(bitmap)?;
    let has_click =
        bitmap_contains(&words, Key::BTN_LEFT.0) || bitmap_contains(&words, Key::BTN_RIGHT.0);
    if !has_click || bitmap_has_non_button_key(&words) {
        Some(ClickSourceClassification::Excluded)
    } else {
        Some(ClickSourceClassification::Candidate)
    }
}

fn parse_hex_bitmap(bitmap: &str) -> Option<Vec<u64>> {
    let words: Vec<u64> = bitmap
        .split_whitespace()
        .map(|word| u64::from_str_radix(word, 16).ok())
        .collect::<Option<_>>()?;
    if words.is_empty() {
        None
    } else {
        Some(words)
    }
}

fn bitmap_contains(words: &[u64], code: u16) -> bool {
    let bit = usize::from(code);
    let from_right = bit / u64::BITS as usize;
    let Some(index) = words.len().checked_sub(from_right + 1) else {
        return false;
    };
    words[index] & (1_u64 << (bit % u64::BITS as usize)) != 0
}

fn bitmap_has_non_button_key(words: &[u64]) -> bool {
    let word_count = usize::from(FIRST_BUTTON_CODE) / u64::BITS as usize;
    words
        .iter()
        .rev()
        .take(word_count)
        .enumerate()
        .any(|(index, word)| {
            // KEY_RESERVED (bit 0) ne suffit pas à identifier un clavier.
            let mask = if index == 0 { !1 } else { u64::MAX };
            word & mask != 0
        })
}

fn set_nonblocking(fd: RawFd, nonblocking: bool) -> io::Result<()> {
    let current = fcntl(fd, FcntlArg::F_GETFL)?;
    let mut flags = OFlag::from_bits_truncate(current);
    flags.set(OFlag::O_NONBLOCK, nonblocking);
    fcntl(fd, FcntlArg::F_SETFL(flags))?;
    Ok(())
}

/// Crée le signal d'arrêt qui réveillera `poll` sans attendre le prochain scan.
fn stop_pipe() -> io::Result<(FdGuard, FdGuard)> {
    let (read_fd, write_fd) = pipe()?;
    let read = FdGuard(read_fd);
    let write = FdGuard(write_fd);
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
            Err(Errno::EAGAIN | Errno::EPIPE) => return,
            Err(error) => {
                eprintln!("iWD Strike Counter : signal d'arrêt evdev impossible : {error}");
                return;
            }
        }
    }
}

fn wait_for_events(descriptors: &mut [PollFd], timeout: i32) -> io::Result<()> {
    loop {
        match poll(descriptors, timeout) {
            Ok(_) => return Ok(()),
            Err(Errno::EINTR) => continue,
            Err(error) => return Err(error.into()),
        }
    }
}

fn remember_failure(failures: &mut HashMap<PathBuf, String>, path: &Path, error: String) {
    if failures.get(path) != Some(&error) {
        eprintln!(
            "iWD Strike Counter : capture evdev indisponible sur {} : {error}",
            path.display()
        );
    }
    failures.insert(path.to_path_buf(), error);
}

fn publish_status(
    status: &SharedCaptureStatus,
    devices: &HashMap<PathBuf, ActiveDevice>,
    failures: &HashMap<PathBuf, String>,
    directory_error: Option<String>,
) {
    let mut device_names: Vec<String> = devices
        .values()
        .map(|active| active.display_name.clone())
        .collect();
    device_names.sort();

    let mut errors: Vec<String> = failures
        .iter()
        .map(|(path, error)| format!("{} : {error}", path.display()))
        .collect();
    if let Some(error) = directory_error {
        errors.push(error);
    }
    errors.sort();
    errors.dedup();

    update_capture_status(status, |current| {
        current.backend = "evdev (Linux)".into();
        current.scanning = false;
        current.active = !device_names.is_empty();
        current.devices = device_names;
        current.errors = errors;
        current.can_retry = true;
    });
}

pub fn spawn_capture(
    ctx: Context,
    events: Sender<AppEvent>,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
) -> CaptureHandle {
    let status = shared_capture_status(CaptureStatus {
        backend: "evdev (Linux)".into(),
        scanning: true,
        can_retry: true,
        ..CaptureStatus::default()
    });
    let (command_tx, command_rx) = mpsc::channel();
    let (stop_read, stop_write) = match stop_pipe() {
        Ok(pipe) => pipe,
        Err(error) => {
            update_capture_status(&status, |current| {
                current
                    .errors
                    .push(format!("Signal d'arrêt impossible : {error}"));
                current.scanning = false;
                current.can_retry = false;
            });
            return CaptureHandle::with_shared_status(status, None, || {});
        }
    };

    let thread_status = status.clone();
    let thread_ignore = ignore_clicks.clone();
    let spawned = thread::Builder::new()
        .name("capture-evdev".into())
        .spawn(move || {
            run_manager(
                ctx,
                events,
                shared,
                thread_ignore,
                thread_status,
                command_rx,
                stop_read,
            );
        });

    match spawned {
        Ok(thread) => {
            let shutdown_ignore = ignore_clicks;
            CaptureHandle::with_shared_status(status, Some(command_tx), move || {
                shutdown_ignore.store(true, Ordering::SeqCst);
                signal_stop(&stop_write);
                if thread.join().is_err() {
                    eprintln!("iWD Strike Counter : le superviseur evdev a paniqué");
                }
            })
        }
        Err(error) => {
            update_capture_status(&status, |current| {
                current
                    .errors
                    .push(format!("Démarrage evdev impossible : {error}"));
                current.scanning = false;
                current.can_retry = false;
            });
            CaptureHandle::with_shared_status(status, None, || {})
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_manager(
    ctx: Context,
    events: Sender<AppEvent>,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
    status: SharedCaptureStatus,
    commands: Receiver<CaptureCommand>,
    stop_read: FdGuard,
) {
    let mut devices: HashMap<PathBuf, ActiveDevice> = HashMap::new();
    let mut failures: HashMap<PathBuf, String> = HashMap::new();
    let mut last_scan: Option<Instant> = None;
    let mut directory_error = None;

    'manager: while !ignore_clicks.load(Ordering::SeqCst) {
        while let Ok(command) = commands.try_recv() {
            match command {
                CaptureCommand::Retry => {
                    failures.clear();
                    last_scan = None;
                    eprintln!("iWD Strike Counter : réessai evdev demandé depuis Paramètres");
                }
            }
        }

        if last_scan.map_or(true, |last| last.elapsed() >= SCAN_INTERVAL) {
            directory_error = scan_devices(Path::new(INPUT_DIRECTORY), &mut devices, &mut failures);
            publish_status(&status, &devices, &failures, directory_error.clone());
            last_scan = Some(Instant::now());
        }

        let mut paths: Vec<PathBuf> = devices.keys().cloned().collect();
        paths.sort();
        let mut descriptors = Vec::with_capacity(paths.len() + 1);
        for path in &paths {
            let fd = devices
                .get(path)
                .expect("chemin evdev collecté depuis la map")
                .device
                .as_raw_fd();
            descriptors.push(PollFd::new(fd, PollFlags::POLLIN));
        }
        descriptors.push(PollFd::new(stop_read.fd(), PollFlags::POLLIN));

        if let Err(error) = wait_for_events(&mut descriptors, COMMAND_POLL_MILLIS) {
            if !ignore_clicks.load(Ordering::SeqCst) {
                eprintln!("iWD Strike Counter : poll evdev impossible : {error}");
                let message =
                    format!("Surveillance evdev arrêtée : {error}. Redémarrez l’application.");
                update_capture_status(&status, |current| {
                    current.active = false;
                    current.can_retry = false;
                    current.errors.push(message.clone());
                });
                let _ = events.send(AppEvent::CaptureStopped(message));
                ctx.request_repaint();
            }
            return;
        }

        let stop_events = descriptors
            .last()
            .and_then(|descriptor| descriptor.revents())
            .unwrap_or_else(PollFlags::empty);
        if ignore_clicks.load(Ordering::SeqCst) || !stop_events.is_empty() {
            break;
        }

        let mut stopped = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let flags = descriptors[index]
                .revents()
                .unwrap_or_else(PollFlags::empty);
            if flags.is_empty() {
                continue;
            }

            if flags.contains(PollFlags::POLLIN) {
                let fetched = devices
                    .get_mut(path)
                    .expect("chemin evdev toujours présent")
                    .device
                    .fetch_events();
                match fetched {
                    Ok(stream) => {
                        for event in stream {
                            if ignore_clicks.load(Ordering::SeqCst) {
                                break 'manager;
                            }
                            if is_click(&event)
                                && !notify_click(&ctx, &events, &shared, &ignore_clicks)
                            {
                                break 'manager;
                            }
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                    Err(error) => stopped.push((path.clone(), error.to_string())),
                }
            }

            if flags.intersects(PollFlags::POLLERR | PollFlags::POLLHUP | PollFlags::POLLNVAL)
                && !stopped.iter().any(|(stopped_path, _)| stopped_path == path)
            {
                stopped.push((path.clone(), format!("événements poll : {flags:?}")));
            }
        }

        if !stopped.is_empty() {
            for (path, error) in stopped {
                devices.remove(&path);
                remember_failure(&mut failures, &path, error);
            }
            publish_status(&status, &devices, &failures, directory_error.clone());
        }
    }

    update_capture_status(&status, |current| current.active = false);
}

fn describe_open_error(source: ClickSourceClassification, error: &io::Error) -> String {
    if error.kind() != io::ErrorKind::PermissionDenied {
        return error.to_string();
    }
    if source == ClickSourceClassification::Candidate {
        "Pointeur détecté, accès refusé par Linux. Les clics de ce périphérique ne sont pas comptés.".into()
    } else {
        "Accès refusé par Linux. Type de périphérique indéterminé.".into()
    }
}

fn scan_devices(
    directory: &Path,
    devices: &mut HashMap<PathBuf, ActiveDevice>,
    failures: &mut HashMap<PathBuf, String>,
) -> Option<String> {
    let paths = match event_paths(directory) {
        Ok(paths) => paths,
        Err(error) => {
            return Some(format!(
                "Impossible de parcourir {} : {error}",
                directory.display()
            ));
        }
    };
    let present: HashSet<PathBuf> = paths
        .iter()
        .map(|path| path.canonicalize().unwrap_or_else(|_| path.clone()))
        .collect();

    let removed: Vec<PathBuf> = devices
        .keys()
        .filter(|path| !present.contains(*path))
        .cloned()
        .collect();
    for path in removed {
        devices.remove(&path);
        eprintln!(
            "iWD Strike Counter : périphérique evdev retiré : {}",
            path.display()
        );
    }
    failures.retain(|path, _| present.contains(path));

    for path in present {
        if devices.contains_key(&path) {
            continue;
        }

        // Ne jamais ouvrir un nœud explicitement non candidat : cela évite les
        // erreurs non pertinentes et ne change pas son ACL ou ses propriétés.
        // L'absence de cache négatif permet de détecter une réutilisation du même
        // numéro event après débranchement/rebranchement.
        let source = classify_click_source(&path);
        if source == ClickSourceClassification::Excluded {
            failures.remove(&path);
            continue;
        }

        // Aucun EVIOCGRAB n'est demandé : la lecture reste passive.
        let device = match Device::open(&path) {
            Ok(device) => device,
            Err(error) => {
                // Un nœud refusé est réessayé au scan suivant et sur commande,
                // car une ACL de session peut changer sans changer son nom.
                remember_failure(failures, &path, describe_open_error(source, &error));
                continue;
            }
        };
        if !is_click_source(&device) {
            failures.remove(&path);
            continue;
        }

        let device_name = device.name().unwrap_or("Périphérique sans nom").to_string();
        let display_name = format!("{device_name} ({})", path.display());
        if let Err(error) = set_nonblocking(device.as_raw_fd(), true) {
            remember_failure(failures, &path, format!("mode non bloquant : {error}"));
            continue;
        }

        eprintln!("iWD Strike Counter : capture passive active sur {display_name}");
        failures.remove(&path);
        devices.insert(
            path,
            ActiveDevice {
                device,
                display_name,
            },
        );
    }
    None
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
    // Le second contrôle conserve l'exclusion des périphériques mixtes même si
    // les propriétés udev sont absentes ou incomplètes.
    device
        .supported_keys()
        .is_some_and(|keys| has_click_button(keys) && !has_non_button_key(keys))
}

fn has_click_button(keys: &AttributeSetRef<Key>) -> bool {
    keys.contains(Key::BTN_LEFT) || keys.contains(Key::BTN_RIGHT)
}

fn has_non_button_key(keys: &AttributeSetRef<Key>) -> bool {
    (1..FIRST_BUTTON_CODE).any(|code| keys.contains(Key(code)))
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
    fn stop_pipe_wakes_event_wait() {
        let (device_read, _device_write) = stop_pipe().unwrap();
        let (stop_read, stop_write) = stop_pipe().unwrap();
        let mut descriptors = vec![
            PollFd::new(device_read.fd(), PollFlags::POLLIN),
            PollFd::new(stop_read.fd(), PollFlags::POLLIN),
        ];
        let waiter = thread::spawn(move || {
            wait_for_events(&mut descriptors, 1_000).unwrap();
            descriptors
        });

        signal_stop(&stop_write);
        let descriptors = waiter.join().unwrap();
        assert!(descriptors[0]
            .revents()
            .unwrap_or_else(PollFlags::empty)
            .is_empty());
        assert!(descriptors[1]
            .revents()
            .unwrap_or_else(PollFlags::empty)
            .contains(PollFlags::POLLIN));
    }

    #[test]
    fn empty_status_is_neutral_and_retryable() {
        let status = shared_capture_status(CaptureStatus::default());
        publish_status(&status, &HashMap::new(), &HashMap::new(), None);
        let snapshot = status.read().unwrap().clone();
        assert_eq!(snapshot.backend, "evdev (Linux)");
        assert!(!snapshot.active);
        assert!(snapshot.can_retry);
        assert!(snapshot.devices.is_empty());
        assert!(snapshot.errors.is_empty());
    }

    #[test]
    fn click_buttons_are_detected_without_motion_axes() {
        let mut keys = AttributeSet::<Key>::new();
        assert!(!has_click_button(&keys));
        keys.insert(Key::KEY_A);
        assert!(!has_click_button(&keys));
        keys.insert(Key::BTN_LEFT);
        assert!(has_click_button(&keys));
        assert!(has_non_button_key(&keys));

        let mut right_only = AttributeSet::<Key>::new();
        right_only.insert(Key::BTN_RIGHT);
        assert!(has_click_button(&right_only));
        assert!(!has_non_button_key(&right_only));
    }

    fn properties(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn udev_classification_is_dynamic_and_excludes_mixed_keyboards() {
        assert_eq!(
            classification_from_udev(&properties(&[("ID_INPUT_MOUSE", "1")])),
            Some(ClickSourceClassification::Candidate)
        );
        assert_eq!(
            classification_from_udev(&properties(&[("ID_INPUT_TOUCHPAD", "1")])),
            Some(ClickSourceClassification::Candidate)
        );
        let pointingstick = properties(&[("ID_INPUT_POINTINGSTICK", "1")]);
        assert_eq!(
            classification_from_udev(&pointingstick),
            Some(ClickSourceClassification::Candidate)
        );
        assert_eq!(
            classification_from_udev(&properties(&[
                ("ID_INPUT_MOUSE", "1"),
                ("ID_INPUT_KEYBOARD", "1"),
            ])),
            Some(ClickSourceClassification::Excluded)
        );
        assert_eq!(
            classification_from_udev(&properties(&[("ID_INPUT_KEYBOARD", "1")])),
            Some(ClickSourceClassification::Excluded)
        );
        assert_eq!(
            classification_from_udev(&properties(&[("ID_INPUT_MOUSE", "0")])),
            None
        );
    }

    #[test]
    fn classification_merge_is_conservative_and_keeps_unknown_retryable() {
        use ClickSourceClassification::{Candidate, Excluded, Unknown};

        assert_eq!(
            merge_click_source_classifications(Some(Candidate), Some(Excluded)),
            Excluded
        );
        assert_eq!(
            merge_click_source_classifications(Some(Excluded), Some(Candidate)),
            Excluded
        );
        assert_eq!(
            merge_click_source_classifications(Some(Candidate), None),
            Candidate
        );
        assert_eq!(
            merge_click_source_classifications(None, Some(Candidate)),
            Candidate
        );
        assert_eq!(merge_click_source_classifications(None, None), Unknown);
    }

    #[test]
    fn denied_access_is_distinct_from_missing_device_and_unknown_source() {
        use ClickSourceClassification::{Candidate, Unknown};

        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        let missing = io::Error::from(io::ErrorKind::NotFound);
        assert!(describe_open_error(Candidate, &denied).contains("Pointeur détecté"));
        assert!(describe_open_error(Unknown, &denied).contains("indéterminé"));
        assert_eq!(
            describe_open_error(Candidate, &missing),
            missing.to_string()
        );
    }

    #[test]
    fn character_ids_are_dynamic_and_validate_sysfs_input() {
        assert_eq!(udev_character_id("13:87\n").as_deref(), Some("c13:87"));
        assert_eq!(udev_character_id("240:513").as_deref(), Some("c240:513"));
        for invalid in ["", "13", "13:", "-1:2", "1:2:3", "1:../2"] {
            assert_eq!(udev_character_id(invalid), None);
        }
    }

    #[test]
    fn native_udev_record_takes_priority_over_legacy_pointer() {
        let props = read_udev_record(Some("c13:87"), "+input:event1", |id| {
            assert_eq!(id, "c13:87");
            Ok("E:ID_INPUT_MOUSE=1\nE:ID_INPUT_KEYBOARD=1".into())
        })
        .unwrap();
        assert_eq!(
            classification_from_udev(&props),
            Some(ClickSourceClassification::Excluded)
        );
    }

    #[test]
    fn missing_native_record_preserves_legacy_lookup() {
        for primary in [None, Some("c13:87")] {
            let props = read_udev_record(primary, "+input:event1", |id| {
                if id == "+input:event1" {
                    Ok("E:ID_INPUT_TOUCHPAD=1".into())
                } else {
                    Err(io::ErrorKind::NotFound.into())
                }
            })
            .unwrap();
            assert_eq!(
                classification_from_udev(&props),
                Some(ClickSourceClassification::Candidate)
            );
        }
    }

    #[test]
    fn udev_database_properties_are_parsed_without_device_names() {
        let database = concat!(
            "P: /devices/virtual/input/input42\n",
            "E:ID_INPUT_TOUCHPAD=1\n",
            "E:ID_INPUT_KEYBOARD=0\n",
            "N:event42\n"
        );
        let parsed = parse_udev_properties(database);
        assert_eq!(
            parsed.get("ID_INPUT_TOUCHPAD").map(String::as_str),
            Some("1")
        );
        assert_eq!(
            parsed.get("ID_INPUT_KEYBOARD").map(String::as_str),
            Some("0")
        );
        assert!(!parsed.contains_key("N"));
    }

    #[test]
    fn sysfs_path_uses_the_input_device_capabilities() {
        assert_eq!(
            sysfs_key_bitmap_path(Path::new("/dev/input/event42")).unwrap(),
            PathBuf::from("/sys/class/input/event42/device/capabilities/key")
        );
    }

    #[test]
    fn hexadecimal_bitmap_parser_accepts_short_and_full_64_bit_groups() {
        let bitmap = concat!(
            "402000000 3803078f800d001 ",
            "feffffdfffefffff fffffffffffffffe"
        );
        let expected = vec![
            0x402000000_u64,
            0x3803078f800d001,
            0xfeffffdfffefffff,
            0xfffffffffffffffe,
        ];
        assert_eq!(parse_hex_bitmap(bitmap), Some(expected));
        assert_eq!(parse_hex_bitmap("10000000000000000"), None);
    }

    fn key_bitmap(codes: &[u16]) -> String {
        let word_count = codes
            .iter()
            .max()
            .map_or(1, |maximum| usize::from(*maximum) / u64::BITS as usize + 1);
        let mut words = vec![0_u64; word_count];
        for code in codes {
            let bit = usize::from(*code);
            words[bit / u64::BITS as usize] |= 1_u64 << (bit % u64::BITS as usize);
        }
        words
            .iter()
            .rev()
            .map(|word| format!("{word:x}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn sysfs_bitmap_classification_handles_buttons_and_mixed_keys() {
        let left_only = key_bitmap(&[Key::BTN_LEFT.0]);
        assert_eq!(parse_hex_bitmap(&left_only).unwrap().len(), 5);
        assert_eq!(
            classification_from_key_bitmap(&left_only),
            Some(ClickSourceClassification::Candidate)
        );
        assert_eq!(
            classification_from_key_bitmap(&key_bitmap(&[Key::BTN_RIGHT.0])),
            Some(ClickSourceClassification::Candidate)
        );
        assert_eq!(
            classification_from_key_bitmap(&key_bitmap(&[Key::BTN_LEFT.0, Key::KEY_A.0,])),
            Some(ClickSourceClassification::Excluded)
        );
        assert_eq!(
            classification_from_key_bitmap(&key_bitmap(&[Key::KEY_A.0])),
            Some(ClickSourceClassification::Excluded)
        );
        assert_eq!(classification_from_key_bitmap("not hexadecimal"), None);
        assert_eq!(classification_from_key_bitmap(""), None);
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

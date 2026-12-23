mod app;
mod audio;
mod capture;
mod core;
mod keystore;
mod message;
mod saver;
mod storage;

use app::{ClickerApp, OPEN_HEIGHT, WIDGET_HEIGHT, WIDGET_WIDTH};
use capture::spawn_capture;
use core::SharedState;
use keystore::SystemKeyStore;
use saver::spawn_saver;
use std::{
    env,
    error::Error,
    path::PathBuf,
    sync::{atomic::AtomicBool, mpsc::channel, Arc, Mutex},
    time::Duration,
};
use storage::Storage;

#[derive(Debug)]
struct Config {
    data_dir: PathBuf,
    save_interval: Duration,
    capture_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            data_dir: default_data_dir(),
            save_interval: Duration::from_secs(300),
            capture_enabled: true,
        }
    }
}

impl Config {
    fn parse<I>(args: I) -> Result<Option<Self>, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut config = Self::default();
        let mut args = args.into_iter();
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "-h" | "--help" => return Ok(None),
                "--no-capture" => config.capture_enabled = false,
                "--data-dir" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "--data-dir attend un chemin".to_string())?;
                    config.data_dir = PathBuf::from(value);
                }
                "--save-interval-secs" => {
                    let value = args.next().ok_or_else(|| {
                        "--save-interval-secs attend un nombre de secondes".to_string()
                    })?;
                    let seconds = value
                        .parse::<u64>()
                        .map_err(|_| format!("Intervalle invalide : {value}"))?;
                    if !(1..=3_600).contains(&seconds) {
                        return Err("L’intervalle doit être entre 1 et 3600 secondes".into());
                    }
                    config.save_interval = Duration::from_secs(seconds);
                }
                _ => return Err(format!("Option inconnue : {argument}")),
            }
        }
        Ok(Some(config))
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("iWD Clicker Counter : {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let Some(config) = Config::parse(env::args().skip(1))? else {
        print_help();
        return Ok(());
    };

    let storage = Storage::new(config.data_dir, SystemKeyStore);
    let loaded = storage.load_or_create()?;
    let shared = Arc::new(Mutex::new(SharedState::new(loaded.snapshot)));
    let (event_tx, event_rx) = channel();
    let (command_tx, command_rx) = channel();
    let save_interval = config.save_interval;
    let capture_enabled = config.capture_enabled;
    let startup_warning = loaded.warning;
    let capture_ignore = Arc::new(AtomicBool::new(false));

    let viewport = eframe::egui::viewport::ViewportBuilder::default()
        .with_app_id("fr.iwd.clicker-counter")
        .with_title("iWD Clicker Counter")
        .with_inner_size([WIDGET_WIDTH, WIDGET_HEIGHT])
        .with_min_inner_size([WIDGET_WIDTH, WIDGET_HEIGHT])
        .with_max_inner_size([WIDGET_WIDTH, OPEN_HEIGHT])
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_active(false);
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "iWD Clicker Counter",
        native_options,
        Box::new(move |creation_context| {
            let ctx = creation_context.egui_ctx.clone();
            let saver = spawn_saver(
                storage,
                Arc::clone(&shared),
                command_tx,
                command_rx,
                event_tx.clone(),
                ctx.clone(),
                save_interval,
            );
            let capture = if capture_enabled {
                Some(spawn_capture(
                    ctx,
                    event_tx,
                    Arc::clone(&shared),
                    Arc::clone(&capture_ignore),
                ))
            } else {
                None
            };
            Box::new(ClickerApp::new(
                shared,
                event_rx,
                saver,
                capture,
                capture_ignore,
                startup_warning,
            ))
        }),
    )?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn default_data_dir() -> PathBuf {
    linux_data_dir(env::var_os("XDG_DATA_HOME"), env::var_os("HOME"))
}

#[cfg(target_os = "linux")]
fn linux_data_dir(
    xdg_data_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> PathBuf {
    if let Some(xdg_data_home) = xdg_data_home {
        return PathBuf::from(xdg_data_home).join("iwd/clicker-counter");
    }
    if let Some(home) = home {
        return PathBuf::from(home).join(".local/share/iwd/clicker-counter");
    }
    PathBuf::from(".").join("iwd-clicker-counter-data")
}

#[cfg(windows)]
fn default_data_dir() -> PathBuf {
    windows_data_dir(env::var_os("LOCALAPPDATA"), env::var_os("USERPROFILE"))
}

#[cfg(windows)]
fn windows_data_dir(
    local_app_data: Option<std::ffi::OsString>,
    user_profile: Option<std::ffi::OsString>,
) -> PathBuf {
    if let Some(local_app_data) = local_app_data.filter(|value| !value.is_empty()) {
        return PathBuf::from(local_app_data)
            .join("iWD")
            .join("ClickerCounter");
    }
    if let Some(user_profile) = user_profile.filter(|value| !value.is_empty()) {
        return PathBuf::from(user_profile)
            .join("AppData")
            .join("Local")
            .join("iWD")
            .join("ClickerCounter");
    }
    PathBuf::from(".").join("iwd-clicker-counter-data")
}

#[cfg(not(any(target_os = "linux", windows)))]
fn default_data_dir() -> PathBuf {
    PathBuf::from(".").join("iwd-clicker-counter-data")
}

fn print_help() {
    println!(
        "iWD Clicker Counter 0.1.0-test.3 : candidate de test IHM Linux et Windows\n\n\
         Options :\n\
           --data-dir CHEMIN          Dossier de sauvegarde de test\n\
           --save-interval-secs N     Sauvegarde groupée, de 1 à 3600 s (défaut : 300, 5 min)\n\
           --no-capture               Interface sans capture native\n\
           -h, --help                 Affiche cette aide\n\n\
         Glisser « iWD » pour déplacer le bloc. La roue dentée déploie le panneau attaché vers le haut.\n\
         La capture native, le déplacement, la transparence et le toujours-au-dessus restent à valider sur chaque système."
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn defaults_are_five_minute_saves() {
        let config = Config::parse(Vec::new()).unwrap().unwrap();
        assert_eq!(config.save_interval, Duration::from_secs(300));
        assert!(config.capture_enabled);
    }

    #[test]
    fn command_line_overrides_are_parsed() {
        let config = Config::parse(strings(&[
            "--data-dir",
            "/tmp/iwd-test",
            "--save-interval-secs",
            "10",
            "--no-capture",
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.data_dir, PathBuf::from("/tmp/iwd-test"));
        assert_eq!(config.save_interval, Duration::from_secs(10));
        assert!(!config.capture_enabled);
    }

    #[test]
    fn invalid_intervals_and_options_are_rejected() {
        assert!(Config::parse(strings(&["--save-interval-secs", "0"])).is_err());
        assert!(Config::parse(strings(&["--save-interval-secs", "3601"])).is_err());
        assert!(Config::parse(strings(&["--unknown"])).is_err());
    }

    #[test]
    fn help_does_not_start_the_application() {
        assert!(Config::parse(strings(&["--help"])).unwrap().is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_data_path_preserves_xdg_and_home_fallbacks() {
        assert_eq!(
            linux_data_dir(Some("/xdg".into()), Some("/home/test".into())),
            PathBuf::from("/xdg/iwd/clicker-counter")
        );
        assert_eq!(
            linux_data_dir(None, Some("/home/test".into())),
            PathBuf::from("/home/test/.local/share/iwd/clicker-counter")
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_data_path_uses_local_app_data_then_profile() {
        assert_eq!(
            windows_data_dir(Some(r"C:\Users\Test\AppData\Local".into()), None),
            PathBuf::from(r"C:\Users\Test\AppData\Local")
                .join("iWD")
                .join("ClickerCounter")
        );
        assert_eq!(
            windows_data_dir(None, Some(r"C:\Users\Test".into())),
            PathBuf::from(r"C:\Users\Test")
                .join("AppData")
                .join("Local")
                .join("iWD")
                .join("ClickerCounter")
        );
    }
}

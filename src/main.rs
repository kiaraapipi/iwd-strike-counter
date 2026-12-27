mod app;
mod audio;
mod badges;
#[cfg(test)]
#[path = "../build_mode.rs"]
mod build_mode;
mod capture;
mod core;
mod fonts;
mod inventory;
mod inventory_view;
mod keystore;
mod message;
mod net;
mod panel;
mod ranking_view;
mod rate;
mod rendering;
mod repository;
mod runtime;
mod saver;
mod v2_ui;
#[allow(dead_code)] // Composants widget autonomes conservés pour les recettes visuelles.
mod widget_view;

use app::{
    default_window_level, with_shadow_margins, ClickerApp, NetworkSession, COMPACT_SIZE,
    NORMAL_SIZE, SETTINGS_CONFIRM_SIZE,
};
use capture::spawn_capture;
use eframe::egui::Vec2;
use keystore::SystemKeyStore;
use rendering::{GlassRenderer, GraphicsErrorApp};
use repository::{FileStateRepository, StateRepository};
use runtime::{MonotonicClock, SharedV2};
use saver::spawn_saver;
use std::{
    env,
    error::Error,
    fs,
    path::{Component, Path, PathBuf},
    sync::{atomic::AtomicBool, mpsc::channel, Arc, Mutex},
    time::Duration,
};

fn total_edit_compiled() -> bool {
    matches!(option_env!("IWD_TOTAL_EDIT"), Some("1"))
}

#[derive(Debug)]
struct Config {
    data_dir: PathBuf,
    data_dir_explicit: bool,
    allow_total_edit: bool,
    save_interval: Duration,
    capture_enabled: bool,
    #[cfg(target_os = "linux")]
    window_backend: WindowBackend,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            data_dir: default_data_dir(),
            data_dir_explicit: false,
            allow_total_edit: false,
            save_interval: Duration::from_secs(300),
            capture_enabled: true,
            #[cfg(target_os = "linux")]
            window_backend: WindowBackend::Auto,
        }
    }
}

impl Config {
    fn parse<I>(args: I) -> Result<Option<Self>, String>
    where
        I: IntoIterator<Item = String>,
    {
        Self::parse_with_total_edit(args, total_edit_compiled())
    }

    fn parse_with_total_edit<I>(args: I, total_edit_compiled: bool) -> Result<Option<Self>, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut config = Self::default();
        let mut args = args.into_iter();
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "-h" | "--help" => return Ok(None),
                #[cfg(target_os = "linux")]
                "--window-backend" => {
                    let value = args.next().ok_or_else(|| {
                        "--window-backend attend auto, x11 ou wayland".to_string()
                    })?;
                    config.window_backend = WindowBackend::parse(&value)?;
                }
                "--no-capture" => config.capture_enabled = false,
                "--allow-total-edit" => {
                    if !total_edit_compiled {
                        return Err(
                            "--allow-total-edit est réservé aux binaires compilés depuis develop, feature/* ou release/* ; main et master sont exclus"
                                .into(),
                        );
                    }
                    config.allow_total_edit = true;
                }
                "--data-dir" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "--data-dir attend un chemin".to_string())?;
                    config.data_dir = PathBuf::from(value);
                    config.data_dir_explicit = true;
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
        if config.allow_total_edit {
            if !config.data_dir_explicit {
                return Err(
                    "--allow-total-edit exige un --data-dir explicite vers un dossier jetable"
                        .into(),
                );
            }
            if paths_refer_to_same_location(&config.data_dir, &default_data_dir()) {
                return Err(
                    "--allow-total-edit refuse le dossier de sauvegarde réel ; choisis un dossier jetable avec --data-dir"
                        .into(),
                );
            }
        }
        Ok(Some(config))
    }
}

fn paths_refer_to_same_location(first: &Path, second: &Path) -> bool {
    match (fs::canonicalize(first), fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => absolute_normalized(first) == absolute_normalized(second),
    }
}

fn absolute_normalized(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            _ => normalized.push(component.as_os_str()),
        }
    }
    normalized
}

#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WindowBackend {
    Auto,
    X11,
    Wayland,
}

#[cfg(target_os = "linux")]
impl WindowBackend {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "auto" => Ok(Self::Auto),
            "x11" => Ok(Self::X11),
            "wayland" => Ok(Self::Wayland),
            _ => Err(format!(
                "Backend invalide : {value}. Valeurs acceptées : auto, x11, wayland"
            )),
        }
    }
}

#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SelectedWindowBackend {
    X11,
    Wayland,
}

#[cfg(target_os = "linux")]
fn select_window_backend(
    requested: WindowBackend,
    x11_available: bool,
    wayland_available: bool,
) -> Result<SelectedWindowBackend, String> {
    match requested {
        WindowBackend::Auto if x11_available => Ok(SelectedWindowBackend::X11),
        WindowBackend::Auto if wayland_available => Ok(SelectedWindowBackend::Wayland),
        WindowBackend::Auto => Err(
            "Aucun backend graphique détecté : DISPLAY, WAYLAND_DISPLAY et WAYLAND_SOCKET sont absents ou vides."
                .into(),
        ),
        WindowBackend::X11 if x11_available => Ok(SelectedWindowBackend::X11),
        WindowBackend::X11 => {
            Err("Backend X11 demandé, mais DISPLAY est absent ou vide.".into())
        }
        WindowBackend::Wayland if wayland_available => Ok(SelectedWindowBackend::Wayland),
        WindowBackend::Wayland => Err(
            "Backend Wayland demandé, mais WAYLAND_DISPLAY et WAYLAND_SOCKET sont absents ou vides."
                .into(),
        ),
    }
}

#[cfg(target_os = "linux")]
fn configure_window_backend(requested: WindowBackend) -> Result<(bool, Option<String>), String> {
    let x11_available = env::var_os("DISPLAY").is_some_and(|value| !value.is_empty());
    let wayland_available = env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty())
        || env::var_os("WAYLAND_SOCKET").is_some_and(|value| !value.is_empty());
    let selected = select_window_backend(requested, x11_available, wayland_available)?;
    match selected {
        SelectedWindowBackend::X11 => {
            env::remove_var("WAYLAND_DISPLAY");
            env::remove_var("WAYLAND_SOCKET");
            let notice = if wayland_available {
                Some(
                    "Backend X11/XWayland sélectionné : panneau attaché et toujours-au-dessus à valider dans cette session."
                        .into(),
                )
            } else {
                None
            };
            Ok((false, notice))
        }
        SelectedWindowBackend::Wayland => Ok((
            true,
            Some(
                "Wayland natif : Options intégrées, glissement désactivé ; règle KWin keepAbove requise pour le toujours-au-dessus."
                    .into(),
            ),
        )),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("iWD Strike Counter : {error}");
        std::process::exit(1);
    }
}

fn offline_identity(data_dir: &Path) -> Result<net::LocalIdentity, net::NetError> {
    let config = net::load_or_create_config(
        data_dir,
        &std::collections::HashSet::new(),
        &mut rand::thread_rng(),
    )?;
    Ok(net::LocalIdentity {
        instance_id: config.instance_id,
        pseudo: config.pseudo,
    })
}

fn run() -> Result<(), Box<dyn Error>> {
    let Some(config) = Config::parse(env::args().skip(1))? else {
        print_help();
        return Ok(());
    };

    #[cfg(target_os = "linux")]
    let (native_wayland, backend_warning) = configure_window_backend(config.window_backend)?;
    #[cfg(not(target_os = "linux"))]
    let native_wayland = false;
    #[cfg(not(target_os = "linux"))]
    let backend_warning: Option<String> = None;
    if let Some(warning) = backend_warning {
        eprintln!("iWD Strike Counter : {warning}");
    }

    let allow_total_edit = config.allow_total_edit && total_edit_compiled();
    let data_dir = config.data_dir.clone();
    let (event_tx, event_rx) = channel();
    let (command_tx, command_rx) = channel();
    let save_interval = config.save_interval;
    let capture_enabled = config.capture_enabled;
    let capture_ignore = Arc::new(AtomicBool::new(false));

    let initial_viewport_size = with_shadow_margins(NORMAL_SIZE);
    let minimum_viewport_size = with_shadow_margins(COMPACT_SIZE);
    let maximum_viewport_size = with_shadow_margins(Vec2::new(
        NORMAL_SIZE.x,
        NORMAL_SIZE.y + SETTINGS_CONFIRM_SIZE.y,
    ));
    let viewport = eframe::egui::viewport::ViewportBuilder::default()
        .with_app_id("fr.iwd.clicker-counter")
        .with_title("iWD Strike Counter")
        .with_inner_size([initial_viewport_size.x, initial_viewport_size.y])
        .with_min_inner_size([minimum_viewport_size.x, minimum_viewport_size.y])
        .with_max_inner_size([maximum_viewport_size.x, maximum_viewport_size.y])
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(true)
        .with_window_level(default_window_level())
        .with_active(false);
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let run_result = eframe::run_native(
        "iWD Strike Counter",
        native_options,
        Box::new(move |creation_context| {
            let ctx = creation_context.egui_ctx.clone();
            ctx.options_mut(|options| options.zoom_with_keyboard = false);
            ctx.set_zoom_factor(1.0);
            ctx.set_visuals(eframe::egui::Visuals::dark());
            fonts::install(&ctx);

            let renderer = match creation_context.gl.as_ref() {
                Some(gl) => GlassRenderer::new(gl.as_ref()),
                None => Err("Le backend OpenGL glow est indisponible.".into()),
            };
            let renderer = match renderer {
                Ok(renderer) => {
                    let diagnostic = renderer.diagnostic();
                    eprintln!(
                        "iWD Strike Counter : OpenGL {} | GLSL {} | {} | {}",
                        diagnostic.version, diagnostic.glsl, diagnostic.vendor, diagnostic.renderer
                    );
                    Arc::new(Mutex::new(renderer))
                }
                Err(error) => {
                    eprintln!("iWD Strike Counter : {error}");
                    return Box::new(GraphicsErrorApp::new(error)) as Box<dyn eframe::App>;
                }
            };

            let badge_textures = match badges::BadgeTextures::new(&ctx) {
                Ok(textures) => textures,
                Err(error) => {
                    eprintln!("iWD Strike Counter : {error}");
                    return Box::new(GraphicsErrorApp::new(error)) as Box<dyn eframe::App>;
                }
            };

            // Lot 5 : le domaine V2 et le réseau ne démarrent qu'après OpenGL.
            // Aucun fichier counter.v1 n'est lu, migré ou supprimé.
            let clock = MonotonicClock::new();
            let repository = FileStateRepository::new(data_dir.clone(), SystemKeyStore);
            let loaded = match repository.load_or_create(clock.now()) {
                Ok(loaded) => loaded,
                Err(error) => {
                    eprintln!("iWD Strike Counter : chargement V2 impossible : {error}");
                    return Box::new(GraphicsErrorApp::new(format!(
                        "Chargement de state.v2 impossible : {error}"
                    ))) as Box<dyn eframe::App>;
                }
            };
            let shared = match SharedV2::new(loaded.state, clock) {
                Ok(shared) => shared,
                Err(error) => {
                    return Box::new(GraphicsErrorApp::new(format!(
                        "Projection V2 initiale impossible : {error}"
                    ))) as Box<dyn eframe::App>;
                }
            };
            let mut startup_warnings = loaded.warnings;
            let (network, identity, identity_persistent) =
                match net::NetworkHandle::spawn(&data_dir, shared.local()) {
                    Ok(handle) => {
                        let identity = handle.identity();
                        (Some(handle), identity, true)
                    }
                    Err(error) => {
                        startup_warnings.push(format!(
                            "Réseau indisponible : {error}. Mode local actif, le comptage continue."
                        ));
                        match offline_identity(&data_dir) {
                            Ok(identity) => (None, identity, true),
                            Err(identity_error) => {
                                startup_warnings.push(format!(
                                    "network.json indisponible : {identity_error}. Identité temporaire non persistée."
                                ));
                                (None, net::temporary_identity(), false)
                            }
                        }
                    }
                };
            let startup_warning = if startup_warnings.is_empty() {
                None
            } else {
                Some(startup_warnings.join(" ; "))
            };
            let saver = spawn_saver(
                repository,
                shared.clone(),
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
                    shared.clone(),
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
                startup_warning,
                native_wayland,
                renderer,
                badge_textures,
                allow_total_edit,
                NetworkSession {
                    data_dir,
                    handle: network,
                    identity,
                    persistent: identity_persistent,
                },
            )) as Box<dyn eframe::App>
        }),
    );

    run_result?;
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
        "iWD Strike Counter {} : Linux et Windows\n\n\
         Options :\n\
           --data-dir CHEMIN          Dossier de sauvegarde de test\n\
           --save-interval-secs N     Sauvegarde groupée, de 1 à 3600 s (défaut : 300, 5 min)\n\
           --no-capture               Interface sans capture native\n",
        env!("CARGO_PKG_VERSION")
    );
    if total_edit_compiled() {
        println!(
            "           --allow-total-edit         Saisie du total dans Options, avec --data-dir jetable\n\
             Mode test : utiliser un dossier neuf, jamais une copie de la sauvegarde réelle.\n\
             La capture reste active : chaque clic physique est compté une seule fois, même dans Options."
        );
    }
    println!(
        "           -h, --help                 Affiche cette aide\n\n\
         --data-dir isole les fichiers, pas les entrées du trousseau système.\n\n\
         Zones utiles : Normal 360 × 202 ; Compact 250 × 80 ; Paramètres 360 × 614.\n\
         Confirmation du Reset : Paramètres étendus à 360 × 752, tiroir mécanique de 240 px.\n\
         Marges transparentes : 64 px par côté pour les ombres externes.\n\
         Viewports natives : Normal 488 × 330 ; Compact 378 × 208.\n\
         Normal ouvert : zone utile 360 × 816, viewport 488 × 944.\n\
         Normal + confirmation : zone utile 360 × 954, viewport 488 × 1082.\n\
         Compact ouvert : zone utile 360 × 694, viewport 488 × 822.\n\
         Compact + confirmation : zone utile 360 × 832, viewport 488 × 960.\n\
         Cible graphique : OpenGL desktop 3.3 et GLSL 3.30 ou plus récents.\n\
         La transparence, le positionnement et le toujours-au-dessus restent à valider sur machine."
    );
    #[cfg(target_os = "linux")]
    println!(
        "\n Sous Linux :\n\
           --window-backend auto|x11|wayland   Backend graphique (défaut : auto)\n\
         auto choisit X11/XWayland si DISPLAY est disponible, sinon Wayland natif.\n\
         Wayland natif utilise des Options intégrées et ne garantit ni glissement ni toujours-au-dessus."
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
        assert!(!config.data_dir_explicit);
        assert!(!config.allow_total_edit);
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
    fn total_edit_requires_an_explicit_directory_other_than_the_real_one() {
        assert!(Config::parse_with_total_edit(strings(&["--allow-total-edit"]), true).is_err());

        let disposable = env::temp_dir()
            .join("iwd-total-edit-config-test")
            .to_string_lossy()
            .into_owned();
        let config = Config::parse_with_total_edit(
            strings(&["--allow-total-edit", "--data-dir", &disposable]),
            true,
        )
        .unwrap()
        .unwrap();
        assert!(config.allow_total_edit);
        assert!(config.data_dir_explicit);
        assert_eq!(config.data_dir, PathBuf::from(disposable.as_str()));

        let default = default_data_dir();
        let default_argument = default.to_string_lossy().into_owned();
        assert!(Config::parse_with_total_edit(
            strings(&["--allow-total-edit", "--data-dir", &default_argument,]),
            true,
        )
        .is_err());
        let alias = default
            .join("..")
            .join(default.file_name().expect("dossier par défaut nommé"));
        let alias_argument = alias.to_string_lossy().into_owned();
        assert!(Config::parse_with_total_edit(
            strings(&["--allow-total-edit", "--data-dir", &alias_argument,]),
            true,
        )
        .is_err());
    }

    #[test]
    fn total_edit_is_rejected_when_the_binary_is_from_an_ineligible_branch() {
        let disposable = env::temp_dir()
            .join("iwd-total-edit-release-test")
            .to_string_lossy()
            .into_owned();
        let error = Config::parse_with_total_edit(
            strings(&["--allow-total-edit", "--data-dir", &disposable]),
            false,
        )
        .unwrap_err();
        assert!(error.contains("réservé"));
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
    fn window_backend_command_line_is_parsed() {
        let config = Config::parse(strings(&["--window-backend", "x11"]))
            .unwrap()
            .unwrap();
        assert_eq!(config.window_backend, WindowBackend::X11);
        assert!(Config::parse(strings(&["--window-backend", "invalid"])).is_err());
        assert!(Config::parse(strings(&["--window-backend"])).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn automatic_backend_prefers_x11_then_wayland() {
        assert_eq!(
            select_window_backend(WindowBackend::Auto, true, true).unwrap(),
            SelectedWindowBackend::X11
        );
        assert_eq!(
            select_window_backend(WindowBackend::Auto, false, true).unwrap(),
            SelectedWindowBackend::Wayland
        );
        assert_eq!(
            select_window_backend(WindowBackend::Auto, true, false).unwrap(),
            SelectedWindowBackend::X11
        );
        assert!(select_window_backend(WindowBackend::Auto, false, false).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn explicit_backend_requires_its_environment() {
        assert_eq!(
            select_window_backend(WindowBackend::X11, true, true).unwrap(),
            SelectedWindowBackend::X11
        );
        assert_eq!(
            select_window_backend(WindowBackend::Wayland, true, true).unwrap(),
            SelectedWindowBackend::Wayland
        );
        assert!(select_window_backend(WindowBackend::X11, false, true).is_err());
        assert!(select_window_backend(WindowBackend::Wayland, true, false).is_err());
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

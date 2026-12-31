use std::process::{Child, Command};

#[derive(Default)]
struct Installer {
    child: Option<Child>,
    message: String,
}

fn launch(install: bool) -> std::io::Result<Child> {
    let helper = std::env::current_exe()?.with_file_name("iwd-input-access");
    if !helper.is_file() {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    Command::new("/usr/bin/pkexec")
        .arg("--disable-internal-agent")
        .arg(helper)
        .arg(if install { "install" } else { "remove" })
        .spawn()
}

impl Installer {
    fn poll(&mut self, ui: &egui::Ui) -> bool {
        let Some(child) = self.child.as_mut() else {
            return false;
        };
        let result = child.try_wait();
        if matches!(result, Ok(None)) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
            return false;
        }
        self.child = None;
        self.message = match result {
            Ok(Some(status)) => match status.code() {
                Some(0) => "Règle mise à jour. Vérifiez la capture après redétection.",
                Some(3) => "Modification impossible. Vérifiez si une règle différente existe.",
                Some(4) => "Règle modifiée. Reconnectez la session.",
                Some(126 | 127) => "Autorisation annulée ou indisponible.",
                _ => "Échec de l’assistant d’autorisation.",
            },
            _ => "Résultat de l’autorisation inconnu.",
        }
        .into();
        true
    }
}

pub(super) fn show(ui: &mut egui::Ui, denied: bool) -> bool {
    use std::sync::Mutex;

    static INSTALLER: Mutex<Installer> = Mutex::new(Installer {
        child: None,
        message: String::new(),
    });
    let mut state = INSTALLER.lock().unwrap_or_else(|e| e.into_inner());
    let retry = state.poll(ui);
    let installed = std::path::Path::new("/etc/udev/rules.d/72-iwd-clicker-counter.rules").exists();
    if installed || denied {
        let label = if installed {
            "Retirer la règle d’accès"
        } else {
            "Autoriser les pointeurs…"
        };
        ui.label("Règle système persistante pour les souris et pavés tactiles. Les applications de la session active pourront aussi lire leurs événements. Confirmation administrateur requise.");
        if installed {
            ui.label("Après retrait, reconnectez les pointeurs ou redémarrez.");
        }
        let response = ui.add_enabled(state.child.is_none(), egui::Button::new(label));
        if response.clicked() && ui.clip_rect().contains_rect(response.rect) {
            match launch(!installed) {
                Ok(child) => {
                    state.child = Some(child);
                    state.message = "Autorisation en attente…".into();
                    ui.ctx().request_repaint();
                }
                Err(_) => {
                    state.message = "Assistant iwd-input-access ou pkexec indisponible.".into();
                }
            }
        }
    }
    if !state.message.is_empty() {
        ui.label(&state.message);
    }
    retry
}

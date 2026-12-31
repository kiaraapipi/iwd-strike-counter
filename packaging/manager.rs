//! Gestionnaire autonome du ZIP. Aucun accès aux données du compteur.
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[cfg(windows)]
const PROGRAM: &str = "iwd-clicker-counter.exe";
#[cfg(not(windows))]
const PROGRAM: &str = "iwd-clicker-counter";
const MARK: &str = ".iwd-managed";
const SIGNATURE: &str = "iwd-strike-counter-v1";

fn absolute(key: &str) -> io::Result<PathBuf> {
    env::var_os(key).map(PathBuf::from).filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other(format!("Dossier utilisateur absent : {key}")))
}

#[cfg(windows)]
fn locations() -> io::Result<(PathBuf, PathBuf)> {
    Ok((absolute("LOCALAPPDATA")?.join("Programs/iWD-Strike-Counter"),
        absolute("APPDATA")?.join("Microsoft/Windows/Start Menu/Programs/iWD Strike Counter.lnk")))
}

#[cfg(not(windows))]
fn locations() -> io::Result<(PathBuf, PathBuf)> {
    let base = absolute("XDG_DATA_HOME").or_else(|_| absolute("HOME").map(|p| p.join(".local/share")))?;
    Ok((base.join("iwd-strike-counter-app"), base.join("applications/iwd-strike-counter.desktop")))
}

#[cfg(windows)]
fn shortcut(program: &Path, link: &Path) -> io::Result<()> {
    let status = std::process::Command::new(absolute("SystemRoot")?.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .env("IWD_TARGET", program).env("IWD_LINK", link)
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "$ErrorActionPreference='Stop'; $s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:IWD_LINK); $s.TargetPath=$env:IWD_TARGET; $s.WorkingDirectory=Split-Path -LiteralPath $env:IWD_TARGET; $s.Save()"])
        .status()?;
    if status.success() && link.is_file() { Ok(()) } else { Err(io::Error::other("Raccourci Windows impossible")) }
}

#[cfg(not(windows))]
fn shortcut(program: &Path, link: &Path) -> io::Result<()> {
    let path = program.to_str().filter(|s| !s.contains(['\n','\r']))
        .ok_or_else(|| io::Error::other("Chemin de lancement invalide"))?;
    let exec = path.replace('\\', r"\\\\").replace('"', r#"\\""#)
        .replace('$', r"\\$").replace(char::from(96), "\\\\\x60").replace('%', "%%");
    fs::write(link, format!("[Desktop Entry]\nType=Application\nName=iWD Strike Counter\nExec=\"{exec}\"\nTerminal=false\nCategories=Utility;\n"))
}

fn run(action: &str) -> io::Result<()> {
    let (dir, link) = locations()?;
    let source = env::current_exe()?.parent().unwrap().to_owned();
    let files = [PROGRAM, "DEMARRAGE.txt", "licenses/Lato-OFL.txt",
        #[cfg(not(windows))] "iwd-input-access"];
    let owned = dir.try_exists()?;
    if owned && (dir.is_symlink() || fs::read_to_string(dir.join(MARK))? != SIGNATURE) {
        return Err(io::Error::other("Dossier non géré par iWD"));
    }
    if !owned && link.try_exists()? {
        return Err(io::Error::other("Un autre raccourci existe déjà"));
    }
    if action == "2" {
        if !owned { return Ok(()); }
        if dir.join("licenses").is_symlink() { return Err(io::Error::other("Lien inattendu")); }
        for file in files {
            let path = dir.join(file);
            if path.try_exists()? { fs::remove_file(path)?; }
        }
        if link.try_exists()? { fs::remove_file(link)?; }
        let _ = fs::remove_dir(dir.join("licenses"));
        fs::remove_file(dir.join(MARK))?;
        let _ = fs::remove_dir(dir);
        return Ok(());
    }
    let stage = dir.with_extension("new");
    let backup = dir.with_extension("old");
    fs::create_dir_all(dir.parent().unwrap())?;
    fs::create_dir_all(link.parent().unwrap())?;
    if backup.try_exists()? { return Err(io::Error::other("Ancienne installation à vérifier")); }
    fs::create_dir(&stage)?;
    let result = (|| {
        fs::create_dir(stage.join("licenses"))?;
        for file in files {
            fs::copy(source.join(file), stage.join(file))?;
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            for file in [PROGRAM, "iwd-input-access"] {
                fs::set_permissions(stage.join(file), fs::Permissions::from_mode(0o755))?;
            }
        }
        fs::write(stage.join(MARK), SIGNATURE)?;
        if owned { fs::rename(&dir, &backup)?; }
        if let Err(e) = fs::rename(&stage, &dir) {
            if owned { fs::rename(&backup, &dir)?; }
            return Err(e);
        }
        if !link.try_exists()? {
            if let Err(e) = shortcut(&dir.join(PROGRAM), &link) {
                fs::rename(&dir, &stage)?;
                if owned { fs::rename(&backup, &dir)?; }
                return Err(e);
            }
        }
        if owned {
            for file in files.into_iter().chain([MARK]) {
                let path = backup.join(file);
                if path.is_file() && !backup.join("licenses").is_symlink() { fs::remove_file(path)?; }
            }
            let _ = fs::remove_dir(backup.join("licenses"));
            fs::remove_dir(backup)?;
        }
        Ok(())
    })();
    if result.is_err() && stage.is_dir() { let _ = fs::remove_dir_all(stage); }
    result
}

#[cfg(not(windows))]
fn graphical() -> bool {
    use std::io::IsTerminal;
    use std::process::Command;
    if io::stdin().is_terminal() || env::var_os("IWD_CI_CONSOLE").is_some() { return false; }
    let kde = Path::new("/usr/bin/kdialog").is_file();
    let mut command = Command::new(if kde { "/usr/bin/kdialog" } else { "/usr/bin/zenity" });
    let text = "Fermez le compteur puis choisissez une opération. Les sauvegardes seront conservées.";
    if kde {
        command.args(["--title", "iWD Strike Counter", "--menu", text, "1", "Installer ou mettre à jour", "2", "Désinstaller"]);
    } else {
        command.args(["--list", "--title=iWD Strike Counter", "--text", text, "--column=N°", "--column=Opération", "1", "Installer ou mettre à jour", "2", "Désinstaller"]);
    }
    let Ok(answer) = command.output() else { return false; };
    let choice = String::from_utf8_lossy(&answer.stdout);
    let action = choice.trim();
    if answer.status.success() && matches!(action, "1" | "2") {
        let result = run(action);
        let message = status_message(action, &result);
        let mut dialog = Command::new(if kde { "/usr/bin/kdialog" } else { "/usr/bin/zenity" });
        if kde {
            dialog.arg(if result.is_ok() { "--msgbox" } else { "--error" });
        } else {
            dialog.arg(if result.is_ok() { "--info" } else { "--error" }).arg("--text");
        }
        let _ = dialog.arg(message).status();
    }
    true
}

fn status_message(action: &str, result: &io::Result<()>) -> String {
    match result {
        Ok(()) if action == "1" => "Ouvrez iWD Strike Counter dans le menu des applications.".into(),
        Ok(()) => "Logiciel retiré. Sauvegardes et autorisations conservées.".into(),
        Err(e) => format!("Opération impossible : {e}"),
    }
}

fn main() {
    #[cfg(not(windows))]
    if graphical() { return; }
    println!("iWD Strike Counter\nFermez le compteur avant de continuer.\n1  Installer ou mettre à jour\n2  Désinstaller en conservant les sauvegardes\nEntrée  Annuler");
    let mut choice = String::new();
    if io::stdin().read_line(&mut choice).is_err() { return; }
    let action = choice.trim();
    if !matches!(action, "1" | "2") { return; }
    let result = run(action);
    println!("{}", status_message(action, &result));
    print!("Appuyez sur Entrée pour quitter.");
    let _ = io::stdout().flush();
    let _ = io::stdin().read_line(&mut choice);
    if result.is_err() { std::process::exit(1); }
}

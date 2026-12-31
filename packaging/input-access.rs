// Standalone Linux installer. No caller-supplied paths, commands or rule text.
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

const RULE: &[u8] = include_bytes!("72-iwd-clicker-counter.rules");
const DEST: &str = "/etc/udev/rules.d/72-iwd-clicker-counter.rules";

fn change(path: &Path, install: bool) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.is_file() || meta.len() != RULE.len() as u64 || fs::read(path)? != RULE {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists));
            }
            if !install {
                fs::remove_file(path)?;
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if install {
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o644)
                    .open(path)?;
                if let Err(e) = file.write_all(RULE).and_then(|_| file.sync_all()) {
                    let _ = fs::remove_file(path);
                    return Err(e);
                }
            }
        }
        Err(e) => return Err(e),
    }
    Ok(())
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let install = match args.next().as_deref().and_then(|arg| arg.to_str()) {
        Some("install") => true,
        Some("remove") => false,
        _ => std::process::exit(2),
    };
    if args.next().is_some() {
        std::process::exit(2);
    }
    if change(Path::new(DEST), install).is_err() {
        std::process::exit(3);
    }
    for args in [
        &["control", "--reload-rules"][..],
        &["trigger", "--subsystem-match=input", "--action=change", "--settle"][..],
    ] {
        if !Command::new("/usr/bin/udevadm")
            .env_clear()
            .args(args)
            .status()
            .is_ok_and(|status| status.success())
        {
            std::process::exit(4);
        }
    }
}

#[test]
fn isolated_rule_lifecycle() {
    let dir = std::env::temp_dir().join(format!("iwd-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("test.rules");
    for install in [true, true, false, false] {
        change(&path, install).unwrap();
        assert_eq!(path.exists(), install);
    }
    fs::write(&path, b"foreign").unwrap();
    assert!(change(&path, true).is_err());
    assert!(change(&path, false).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"foreign");
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink("/dev/null", &path).unwrap();
    assert!(change(&path, true).is_err());
    assert!(change(&path, false).is_err());
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

"""Exercise the packaged manager only in a disposable user profile."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

windows = sys.platform == "win32"
suffix = ".exe" if windows else ""
with tempfile.TemporaryDirectory() as work:
    home = Path(work) / "Profil de Zoé & Cie"
    env = dict(os.environ, HOME=str(home), LOCALAPPDATA=str(home), APPDATA=str(home),
               XDG_DATA_HOME=str(home), IWD_CI_CONSOLE="1")
    data = home / ("iWD/ClickerCounter" if windows else "iwd/clicker-counter")
    data.mkdir(parents=True)
    save = data / "state.v2"
    save.write_bytes(b"progress")
    folder = home / ("Programs/iWD-Strike-Counter" if windows else "iwd-strike-counter-app")
    link = home / ("Microsoft/Windows/Start Menu/Programs/iWD Strike Counter.lnk"
                   if windows else "applications/iwd-strike-counter.desktop")
    with zipfile.ZipFile(next(Path(sys.argv[1]).glob("*.zip"))) as archive:
        archive.extractall(work)
        for info in archive.infolist():
            if not windows and info.external_attr >> 16 & 0o100:
                (Path(work) / info.filename).chmod(0o755)
    manager = next(Path(work).rglob("Gestion-iWD" + suffix))
    source = manager.parent / ("iwd-clicker-counter" + suffix)
    installed = folder / source.name

    def choose(key, success=True):
        result = subprocess.run([manager], input=(key + "\n\n").encode(), cwd=work,
                                env=env, timeout=30)
        assert result.returncode == (0 if success else 1)
        assert save.read_bytes() == b"progress"

    choose("")
    assert not folder.exists()
    folder.mkdir(parents=True)
    choose("1", False)
    folder.rmdir()
    choose("1")
    assert installed.read_bytes() == source.read_bytes() and link.is_file()
    if not windows:
        assert os.access(folder / "iwd-input-access", os.X_OK)
        assert f'Exec="{installed}"' in link.read_text()
    else:
        subprocess.run(["powershell.exe", "-NoProfile", "-Command",
                        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:CHECK_LINK); "
                        "if ($s.TargetPath -ne $env:CHECK_TARGET) {exit 1}"],
                       env=dict(env, CHECK_LINK=str(link), CHECK_TARGET=str(installed)), check=True)
    subprocess.run([installed, "--help"], cwd=work, env=env, check=True, timeout=20)
    old = installed.read_bytes()
    source.unlink()
    choose("1", False)
    assert installed.read_bytes() == old
    source.write_bytes(b"version 2")
    choose("1")
    assert installed.read_bytes() == b"version 2"
    choose("2")
    assert not folder.exists() and not link.exists()
    choose("2")

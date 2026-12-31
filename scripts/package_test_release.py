#!/usr/bin/env python3
"""Construit un ZIP versionné et son empreinte SHA-256."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import stat
import subprocess
import tempfile
import sys
import zipfile
from pathlib import Path

VERSION_PATTERN = re.compile(r"^[A-Za-z0-9][A-Za-z0-9.+-]*$")
PACKAGE_STEM_PATTERN = re.compile(r"^[A-Za-z0-9][A-Za-z0-9.+_-]*$")
FIXED_ZIP_TIMESTAMP = (1980, 1, 1, 0, 0, 0)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True)
    parser.add_argument("--platform", required=True, choices=("linux", "windows"))
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument(
        "--package-stem",
        help="nom complet de l’archive, avec le suffixe de plateforme",
    )
    parser.add_argument(
        "--notes",
        type=Path,
        help="remplace les notes de release, en conservant le nom du fichier",
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    if not VERSION_PATTERN.fullmatch(args.version):
        raise SystemExit(f"Version invalide pour un nom de paquet : {args.version!r}")

    root = Path(__file__).resolve().parent.parent
    binary = args.binary.resolve()
    output_dir = args.output_dir.resolve()
    if not binary.is_file():
        raise SystemExit(f"Binaire introuvable : {binary}")

    release_notes_name = f"RELEASE-NOTES-{args.version}.md"
    acceptance_name = f"ACCEPTATION-{args.platform.upper()}.md"
    package_stem = args.package_stem or (
        f"iwd-strike-counter-{args.version}-{args.platform}-x86_64"
    )
    if not PACKAGE_STEM_PATTERN.fullmatch(package_stem):
        raise SystemExit(f"Nom de paquet invalide : {package_stem!r}")
    platform_marker = f"-{args.platform}-"
    if platform_marker not in package_stem or not package_stem.endswith("-x86_64"):
        raise SystemExit(
            f"Le nom de paquet doit contenir {platform_marker!r} et se terminer "
            f"par '-x86_64' : {package_stem!r}"
        )
    notes_source = args.notes.resolve() if args.notes else root / release_notes_name
    notes_name = args.notes.name if args.notes else release_notes_name
    binary_name = "iwd-clicker-counter.exe" if args.platform == "windows" else "iwd-clicker-counter"

    sources = [
        (binary, Path(binary_name)),
        (root / "packaging" / "DEMARRAGE.txt", Path("DEMARRAGE.txt")),
        (root / "README.md", Path("README.md")),
        (root / "ROADMAP-V1.md", Path("ROADMAP-V1.md")),
        (notes_source, Path(notes_name)),
        (root / "tests" / acceptance_name, Path("tests") / acceptance_name),
        (
            root / "assets" / "fonts" / "OFL.txt",
            Path("licenses") / "Lato-OFL.txt",
        ),
        (
            root / "assets" / "fonts" / "SOURCE.md",
            Path("licenses") / "Lato-SOURCE.md",
        ),
        (
            root / "assets" / "fonts" / "METADATA.pb",
            Path("licenses") / "Lato-METADATA.pb",
        ),
        (
            root / "docs" / "v0.3-rendering-spike.md",
            Path("docs") / "v0.3-rendering-spike.md",
        ),
    ]
    if notes_name == "DEV-BUILD.txt":
        launcher = "Test-P21.cmd" if args.platform == "windows" else "Test-P21.sh"
        sources.append((root / "packaging" / launcher, Path(launcher)))
        sources.append((root / "tests/QUALIFICATION-P21.txt", Path("QUALIFICATION-P21.txt")))
    badge_acceptance = root / "tests" / "ACCEPTATION-V1-BADGES.md"
    if badge_acceptance.is_file():
        sources.append((badge_acceptance, Path("tests") / badge_acceptance.name))
    if args.platform != ("windows" if sys.platform == "win32" else "linux"):
        raise SystemExit("Construire le gestionnaire sur la plateforme cible")
    helper_dir = tempfile.TemporaryDirectory(prefix="iwd-package-")
    manager = Path(helper_dir.name) / ("Gestion-iWD.exe" if args.platform == "windows" else "Gestion-iWD")
    subprocess.run(
        ["rustc", "--edition=2021", "-O", str(root / "packaging/manager.rs"), "-o", str(manager)],
        check=True,
    )
    sources.append((manager, Path(manager.name)))
    if args.platform == "linux":
        helper = Path(helper_dir.name) / "iwd-input-access"
        subprocess.run(
            ["rustc", "--edition=2021", "-O", str(root / "packaging/input-access.rs"), "-o", str(helper)],
            check=True,
        )
        sources.append((helper, Path("iwd-input-access")))
        sources.extend(
            [
                (root / "scripts" / "install-input-access.sh", Path("scripts/install-input-access.sh")),
                (root / "scripts" / "uninstall-input-access.sh", Path("scripts/uninstall-input-access.sh")),
                (root / "scripts" / "measure-process.sh", Path("scripts/measure-process.sh")),
                (
                    root / "packaging" / "72-iwd-clicker-counter.rules",
                    Path("packaging/72-iwd-clicker-counter.rules"),
                ),
            ]
        )
    else:
        sources.append(
            (
                root / "scripts" / "measure-process.ps1",
                Path("scripts/measure-process.ps1"),
            )
        )

    required_licenses = {
        Path("licenses") / "Lato-OFL.txt",
        Path("licenses") / "Lato-SOURCE.md",
        Path("licenses") / "Lato-METADATA.pb",
    }
    packaged_paths = {relative for _, relative in sources}
    missing_licenses = sorted(
        path.as_posix() for path in required_licenses - packaged_paths
    )
    if missing_licenses:
        raise SystemExit(f"Licences absentes du paquet : {missing_licenses}")

    for source, _ in sources:
        if not source.is_file():
            raise SystemExit(f"Fichier de paquet introuvable : {source}")

    output_dir.mkdir(parents=True, exist_ok=True)
    zip_path = output_dir / f"{package_stem}.zip"
    checksum_path = output_dir / f"{package_stem}.zip.sha256"

    entries = []
    for source, relative_path in sources:
        entries.append(
            {
                "source": source,
                "relative": relative_path,
                "archive": Path(package_stem) / relative_path,
                "sha256": sha256_file(source),
            }
        )
    entries.sort(key=lambda entry: entry["archive"].as_posix())

    sums = "".join(
        f"{entry['sha256']}  ./{entry['relative'].as_posix()}\n" for entry in entries
    )
    sums_path = output_dir / ".package-SHA256SUMS.txt"
    sums_path.write_text(sums, encoding="utf-8", newline="\n")
    entries.append(
        {
            "source": sums_path,
            "relative": Path("SHA256SUMS.txt"),
            "archive": Path(package_stem) / "SHA256SUMS.txt",
            "sha256": sha256_file(sums_path),
        }
    )
    entries.sort(key=lambda entry: entry["archive"].as_posix())

    with zipfile.ZipFile(
        zip_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9
    ) as archive:
        for entry in entries:
            source = entry["source"]
            info = zipfile.ZipInfo(entry["archive"].as_posix(), FIXED_ZIP_TIMESTAMP)
            info.create_system = 3
            mode = stat.S_IMODE(source.stat().st_mode)
            if source.name == "Test-P21.sh":
                mode = 0o755
            info.external_attr = (stat.S_IFREG | mode) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, source.read_bytes(), compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)

    helper_dir.cleanup()
    sums_path.unlink()
    with zipfile.ZipFile(zip_path) as archive:
        corrupt_entry = archive.testzip()
        if corrupt_entry is not None:
            raise SystemExit(f"Entrée ZIP corrompue : {corrupt_entry}")
        actual_names = sorted(archive.namelist())
        expected_names = sorted(entry["archive"].as_posix() for entry in entries)
        if actual_names != expected_names:
            raise SystemExit("Le contenu du ZIP ne correspond pas à la liste prévue")
        for entry in entries:
            archived_bytes = archive.read(entry["archive"].as_posix())
            archived_sha256 = hashlib.sha256(archived_bytes).hexdigest()
            if archived_sha256 != entry["sha256"]:
                raise SystemExit(
                    f"Empreinte interne incorrecte : {entry['archive'].as_posix()}"
                )

    archive_sha256 = sha256_file(zip_path)
    checksum_path.write_text(
        f"{archive_sha256}  {zip_path.name}\n", encoding="utf-8", newline="\n"
    )
    print(
        json.dumps(
            {
                "package_stem": package_stem,
                "zip": str(zip_path),
                "sha256": str(checksum_path),
                "archive_sha256": archive_sha256,
                "files": [entry["archive"].as_posix() for entry in entries],
            },
            ensure_ascii=False,
            indent=2,
        )
    )


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Contrôles statiques de la règle udev et de sa livraison dans le ZIP."""

from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RULE_NAME = "72-iwd-clicker-counter.rules"
LEGACY_RULE_NAME = "99-iwd-clicker-counter.rules"
POINTER_PROPERTIES = (
    "ID_INPUT_MOUSE",
    "ID_INPUT_TOUCHPAD",
    "ID_INPUT_POINTINGSTICK",
)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(f"Packaging capture invalide : {message}")


def active_rule_lines(text: str) -> list[str]:
    return [
        line.strip()
        for line in text.splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]


def main() -> None:
    rule_path = ROOT / "packaging" / RULE_NAME
    legacy_path = ROOT / "packaging" / LEGACY_RULE_NAME
    require(rule_path.is_file(), f"{RULE_NAME} est absent")
    if legacy_path.exists():
        legacy_lines = active_rule_lines(legacy_path.read_text(encoding="utf-8"))
        require(not legacy_lines, f"{LEGACY_RULE_NAME} doit être inerte")

    rule_text = rule_path.read_text(encoding="utf-8")
    lines = active_rule_lines(rule_text)
    require(len(lines) == 6, "six règles add/change sont attendues")

    for action in ("add", "change"):
        for prop in POINTER_PROPERTIES:
            matches = [
                line
                for line in lines
                if f'ACTION=="{action}"' in line and f"ENV{{{prop}}}==\"1\"" in line
            ]
            require(len(matches) == 1, f"règle unique attendue pour {action}/{prop}")
            line = matches[0]
            for fragment in (
                'SUBSYSTEM=="input"',
                'KERNEL=="event*"',
                'ENV{ID_INPUT_KEYBOARD}!="1"',
                'TAG+="uaccess"',
            ):
                require(fragment in line, f"{fragment} absent pour {action}/{prop}")
            require("ID_VENDOR_ID" not in line, "aucun vendeur ne doit être figé")
            require("ID_MODEL_ID" not in line, "aucun modèle ne doit être figé")

    install = (ROOT / "scripts" / "install-input-access.sh").read_text(encoding="utf-8")
    uninstall = (ROOT / "scripts" / "uninstall-input-access.sh").read_text(
        encoding="utf-8"
    )
    package = (ROOT / "scripts" / "package_test_release.py").read_text(encoding="utf-8")
    for name, content in (
        ("installateur", install),
        ("désinstallateur", uninstall),
        ("packaging ZIP", package),
    ):
        require(RULE_NAME in content, f"{RULE_NAME} absent du {name}")
    require(LEGACY_RULE_NAME not in package, "l'ancienne règle ne doit pas être livrée")
    require(LEGACY_RULE_NAME in install, "l'installateur doit détecter l'ancienne règle")
    require(LEGACY_RULE_NAME in uninstall, "le désinstallateur doit lister l'ancienne règle")
    require("read -r -p" in install, "confirmation interactive absente de l'installateur")
    require("read -r -p" in uninstall, "confirmation interactive absente du désinstallateur")

    print("Packaging capture : OK, règle 72 dynamique et références ZIP synchronisées.")


if __name__ == "__main__":
    main()

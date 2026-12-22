#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SOURCE="$ROOT/packaging/99-iwd-clicker-counter.rules"
DEST="/etc/udev/rules.d/99-iwd-clicker-counter.rules"

if [[ ! -f "$SOURCE" ]]; then
    printf 'Règle introuvable : %s\n' "$SOURCE" >&2
    exit 1
fi
if ! command -v udevadm >/dev/null 2>&1; then
    printf 'udevadm est introuvable.\n' >&2
    exit 1
fi

printf 'Ce script installe %s avec sudo.\n' "$DEST"
printf 'Il donne à la session active un accès aux périphériques souris éligibles, sans grab exclusif.\n'
read -r -p 'Continuer ? [o/N] ' answer
case "$answer" in
    o|O|oui|OUI|yes|YES) ;;
    *) printf 'Annulé.\n'; exit 0 ;;
esac

sudo install -m 0644 "$SOURCE" "$DEST"
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=input --action=change

printf '\nInstallation terminée. Reconnectez la souris et fermez puis rouvrez la session Plasma.\n'
printf 'Pour retirer la règle : bash scripts/uninstall-input-access.sh\n'

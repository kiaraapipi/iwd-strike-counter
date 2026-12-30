#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SOURCE="$ROOT/packaging/72-iwd-clicker-counter.rules"
DEST="/etc/udev/rules.d/72-iwd-clicker-counter.rules"
LEGACY_DEST="/etc/udev/rules.d/99-iwd-clicker-counter.rules"

if [[ ! -f "$SOURCE" ]]; then
    printf 'Règle introuvable : %s\n' "$SOURCE" >&2
    exit 1
fi
if ! command -v udevadm >/dev/null 2>&1; then
    printf 'udevadm est introuvable.\n' >&2
    exit 1
fi

printf 'Ce script installe %s avec sudo.\n' "$DEST"
printf 'Il donne à la session active un accès aux souris, Touchpads et pointingsticks détectés dynamiquement.\n'
printf 'Les périphériques mixtes clavier/pointeur restent exclus. Aucun grab exclusif n’est ajouté.\n'
read -r -p 'Continuer ? [o/N] ' answer
case "$answer" in
    o|O|oui|OUI|yes|YES) ;;
    *) printf 'Annulé.\n'; exit 0 ;;
esac

replace_legacy=0
if [[ -e "$LEGACY_DEST" ]]; then
    printf 'Ancienne règle détectée : %s\n' "$LEGACY_DEST"
    read -r -p 'La supprimer et la remplacer par la règle 72 ? [o/N] ' legacy_answer
    case "$legacy_answer" in
        o|O|oui|OUI|yes|YES) replace_legacy=1 ;;
        *) printf 'Annulé. Aucun fichier n’a été modifié.\n'; exit 0 ;;
    esac
fi

sudo install -m 0644 "$SOURCE" "$DEST"
if [[ "$replace_legacy" -eq 1 ]]; then
    sudo rm -f -- "$LEGACY_DEST"
fi
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=input --action=change

printf '\nInstallation terminée. Relancez iWD Strike Counter puis Réessayer la détection.\n'
printf 'Si un accès reste refusé, reconnectez le pointeur et fermez puis rouvrez la session Plasma.\n'
printf 'Pour retirer la règle : bash scripts/uninstall-input-access.sh\n'

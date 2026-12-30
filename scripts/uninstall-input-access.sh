#!/usr/bin/env bash
set -euo pipefail

DEST="/etc/udev/rules.d/72-iwd-clicker-counter.rules"
LEGACY_DEST="/etc/udev/rules.d/99-iwd-clicker-counter.rules"
targets=()
[[ -e "$DEST" ]] && targets+=("$DEST")
[[ -e "$LEGACY_DEST" ]] && targets+=("$LEGACY_DEST")

if [[ ${#targets[@]} -eq 0 ]]; then
    printf 'Aucune règle iWD Strike Counter à retirer.\n'
    exit 0
fi

printf 'Fichiers qui seront supprimés avec sudo :\n'
printf '  %s\n' "${targets[@]}"
read -r -p 'Confirmer la suppression de ces règles iWD ? [o/N] ' answer
case "$answer" in
    o|O|oui|OUI|yes|YES) ;;
    *) printf 'Annulé.\n'; exit 0 ;;
esac

sudo rm -f -- "${targets[@]}"
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=input --action=change
printf 'Règle(s) retirée(s). Fermez puis rouvrez la session Plasma pour actualiser les droits.\n'

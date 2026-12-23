#!/usr/bin/env bash
set -euo pipefail

DEST="/etc/udev/rules.d/99-iwd-clicker-counter.rules"
read -r -p 'Retirer la règle udev de iWD Strike Counter avec sudo ? [o/N] ' answer
case "$answer" in
    o|O|oui|OUI|yes|YES) ;;
    *) printf 'Annulé.\n'; exit 0 ;;
esac

sudo rm -f "$DEST"
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=input --action=change
printf 'Règle retirée. Fermez puis rouvrez la session Plasma pour actualiser les droits.\n'

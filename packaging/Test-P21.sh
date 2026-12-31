#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
export LC_NUMERIC=C
report="Mesure-$(date +%Y%m%d-%H%M%S)-$$.csv"
bash scripts/measure-process.sh ./iwd-clicker-counter --data-dir ./profil-p21 --save-interval-secs 10 > "$report"

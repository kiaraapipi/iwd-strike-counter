#!/usr/bin/env bash
# Vérifie et compile le counter sur Bazzite sans modifier les sources ni
# toucher aux paramètres système. Les dépendances Linux sont documentées dans
# DEVELOPPEMENT.md.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if ! command -v cargo >/dev/null 2>&1; then
  printf 'Erreur : cargo est introuvable. Installer Rust 1.75 ou plus récent.\n' >&2
  exit 1
fi

cargo fmt --all -- --check
cargo test --all-targets --locked

if command -v glslangValidator >/dev/null 2>&1; then
  python3 scripts/check_render_shaders.py
else
  python3 scripts/check_render_shaders.py --skip-glslang
  printf 'Avertissement : glslangValidator est absent, compilation GLSL non exécutée.\n' >&2
fi

cargo build --release --locked
printf '\nBinaire : %s/target/release/iwd-clicker-counter\n' "$ROOT_DIR"
printf 'La validation visuelle, toujours-au-dessus et les mesures RSS/CPU restent à faire sur la machine cible.\n'

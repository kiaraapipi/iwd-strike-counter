#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

for tool in cargo rustc; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Outil manquant : %s. Voir README.md pour la préparation Bazzite.\n' "$tool" >&2
        exit 1
    fi
done

if ! cargo fmt --version >/dev/null 2>&1; then
    printf 'Composant rustfmt manquant.\n' >&2
    exit 1
fi
if ! cargo clippy --version >/dev/null 2>&1; then
    printf 'Composant clippy manquant.\n' >&2
    exit 1
fi

printf '\n== Format ==\n'
cargo fmt
cargo fmt --check
printf '\n== Clippy ==\n'
cargo clippy --all-targets -- -D warnings
printf '\n== Tests unitaires ==\n'
cargo test
printf '\n== Compilation release ==\n'
cargo build --release
printf '\nBinaire : %s/target/release/iwd-clicker-counter\n' "$ROOT"
printf 'Ce résultat valide la compilation et les tests, pas encore les performances en jeu.\n'

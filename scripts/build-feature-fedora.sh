#!/usr/bin/env bash
# Construit et package le commit exact d’une branche de développement dans Fedora 45.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

for name in DEV_BRANCH DEV_COMMIT DEV_STEM; do
  if [[ -z "${!name:-}" ]]; then
    printf 'Variable obligatoire absente : %s\n' "$name" >&2
    exit 1
  fi
done

if [[ ! "$DEV_COMMIT" =~ ^[0-9a-f]{40}$ ]]; then
  printf 'Commit Git complet invalide : %s\n' "$DEV_COMMIT" >&2
  exit 1
fi
if [[ "$DEV_STEM" != *-linux-fedora45-x86_64 ]]; then
  printf 'Nom de paquet Fedora 45 invalide : %s\n' "$DEV_STEM" >&2
  exit 1
fi

# Même allowlist que build_mode.rs. DEV_BASE_BRANCH est la branche cible
# lorsqu’un packaging de PR est demandé ; une cible main/release désactive
# le mode admin même si la branche source est une feature.
branch_allows_total_edit() {
  local branch=$1
  local suffix component
  local components=()
  if [[ "$branch" == 'develop' ]]; then
    return 0
  fi
  if [[ "$branch" != feature/* ]]; then
    return 1
  fi
  suffix=${branch#feature/}
  if [[ -z "$suffix" || "$suffix" == /* || "$suffix" == */ || "$suffix" == *//* ]]; then
    return 1
  fi
  if [[ "$suffix" == *[[:space:]]* ]]; then
    return 1
  fi
  IFS='/' read -r -a components <<< "$suffix"
  for component in "${components[@]}"; do
    if [[ -z "$component" || "$component" == '.' || "$component" == '..' ]]; then
      return 1
    fi
  done
  return 0
}

if ! branch_allows_total_edit "$DEV_BRANCH"; then
  printf 'Branche de développement invalide pour ce packaging : %s\n' "$DEV_BRANCH" >&2
  exit 1
fi

total_edit_expected=1
if [[ -n "${DEV_BASE_BRANCH:-}" ]] && ! branch_allows_total_edit "$DEV_BASE_BRANCH"; then
  total_edit_expected=0
fi

version=$(tr -d '\r\n' < PACKAGE_VERSION)
cargo_version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1 | tr -d '\r')
if [[ -z "$version" || "$cargo_version" != "${version}.0" ]]; then
  printf 'Versions incohérentes : PACKAGE_VERSION=%s, Cargo.toml=%s\n' \
    "$version" "$cargo_version" >&2
  exit 1
fi

# Le conteneur est jetable : les dépendances ne sont pas installées sur l’hôte.
# Fedora nomme ces deux paquets glslang et wayland-devel, contrairement à Ubuntu.
packages=(
  gcc python3 glslang pkgconf-pkg-config dbus-devel alsa-lib-devel
  libX11-devel libXcursor-devel libXrandr-devel libXi-devel libXinerama-devel
  wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel
  curl ca-certificates
)
missing_packages=()
for package in "${packages[@]}"; do
  if ! rpm -q "$package" >/dev/null 2>&1; then
    missing_packages+=("$package")
  fi
done
if [[ ${#missing_packages[@]} -gt 0 ]]; then
  dnf install -y --setopt=install_weak_deps=False "${missing_packages[@]}"
fi
dnf clean all

for tool in python3 curl glslangValidator pkg-config; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    printf 'Outil requis absent après installation : %s\n' "$tool" >&2
    exit 1
  fi
done

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export PATH="$CARGO_HOME/bin:$PATH"
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
  sh -s -- -y --profile minimal --default-toolchain stable --no-modify-path
rustup component add clippy rustfmt --toolchain stable

cargo fmt --all -- --check
python3 scripts/check_render_shaders.py
python3 -m py_compile \
  scripts/package_test_release.py \
  scripts/check_render_shaders.py \
  scripts/check_msrv_metadata.py
bash -n \
  scripts/build-bazzite.sh \
  scripts/build-feature-fedora.sh \
  scripts/measure-process.sh \
  scripts/install-input-access.sh \
  scripts/uninstall-input-access.sh
cargo test --all-targets --locked
cargo clippy --all-targets --locked -- -D warnings
cargo build --release --locked

binary=target/release/iwd-clicker-counter
metadata_dir="$PWD/target/dev-package"
mkdir -p "$metadata_dir"
"$binary" --help | tee "$metadata_dir/help.txt"
grep -F "iWD Strike Counter ${version}" "$metadata_dir/help.txt"
grep -F "300, 5 min" "$metadata_dir/help.txt"
if [[ "$total_edit_expected" -eq 1 ]]; then
  grep -F -- "--allow-total-edit" "$metadata_dir/help.txt"
  "$binary" --allow-total-edit --data-dir "$metadata_dir/admin-probe" --help \
    > "$metadata_dir/admin-probe.txt" 2>&1
else
  if grep -F -- "--allow-total-edit" "$metadata_dir/help.txt"; then
    printf 'Le mode admin apparaît dans un build dont la branche cible est interdite.\n' >&2
    exit 1
  fi
  if "$binary" --allow-total-edit --data-dir "$metadata_dir/admin-probe" --help \
    > "$metadata_dir/admin-probe.txt" 2>&1; then
    printf 'Le mode admin est accepté dans un build interdit.\n' >&2
    exit 1
  fi
  grep -F 'réservé' "$metadata_dir/admin-probe.txt"
fi

os_pretty=$(source /etc/os-release && printf '%s' "$PRETTY_NAME")
{
  printf 'iWD Strike Counter - archive de développement NON VALIDÉE\n\n'
  printf 'Branche : %s\n' "$DEV_BRANCH"
  printf 'Commit exact : %s\n' "$DEV_COMMIT"
  printf 'Version interne : %s (Cargo.toml %s), volontairement inchangée\n' \
    "$version" "$cargo_version"
  printf 'Construction : %s, via GitHub Actions\n' "$os_pretty"
  printf 'Compilateur : %s\n' "$(rustc --version)"
  printf 'Cible : Linux x86_64, OpenGL desktop 3.3 / GLSL 3.30 ou plus récent\n\n'
  printf 'Cette archive porte le nom de la branche et du commit, pas le numéro 0.3.\n'
  printf 'Elle ne constitue ni une release, ni une validation de release/0.3.\n'
  printf 'La compilation ne prouve ni la compatibilité du GPU, ni la fidélité visuelle,\n'
  printf 'ni la transparence, ni la capture, ni le positionnement, ni les ressources.\n\n'
  printf 'Premier essai conseillé après extraction, avec un dossier jetable neuf :\n'
  printf '  chmod +x iwd-clicker-counter\n'
  printf '  TEST_DIR="$(mktemp -d /tmp/iwd-clicker-smoke.XXXXXX)"\n'
  printf '  ./iwd-clicker-counter --window-backend x11 --no-capture --data-dir "$TEST_DIR"\n\n'
  printf 'Sur une session Wayland, x11 utilise le chemin XWayland lorsqu’il est disponible.\n'
  printf 'Le mode --no-capture ne compte pas les clics. Pour le test de capture, suivre\n'
  printf 'tests/ACCEPTATION-LINUX.md et installer la règle udev seulement si nécessaire.\n'
  if [[ -f tests/ACCEPTATION-V1-BADGES.md ]]; then
    printf 'Pour les badges V1, suivre aussi tests/ACCEPTATION-V1-BADGES.md.\n'
    if [[ "$total_edit_expected" -eq 1 ]]; then
      printf 'Mode test des totaux compilé pour %s, avec capture et dossier neuf :\n' "$DEV_BRANCH"
      printf '  TEST_DIR="$(mktemp -d /tmp/iwd-badges-admin.XXXXXX)"\n'
      printf '  ./iwd-clicker-counter --window-backend x11 --data-dir "$TEST_DIR" --allow-total-edit\n'
      printf 'Saisir le total dans Options, puis fermer les Options pour compter les clics.\n'
      printf 'Conserver TEST_DIR pour le test de persistance. Ne jamais copier la sauvegarde réelle.\n'
    else
      printf 'Mode admin absent : branche cible interdite (%s).\n' "${DEV_BASE_BRANCH:-inconnue}"
    fi
  fi
  printf '%s\n' '--data-dir isole les fichiers, pas les entrées du trousseau système.'
  printf '\nDépendances dynamiques relevées dans le conteneur de construction :\n'
  printf 'Elles ne constituent pas un diagnostic des bibliothèques du PC cible.\n'
  ldd "$binary"
} > "$metadata_dir/DEV-BUILD.txt"

python3 scripts/package_test_release.py \
  --version "$version" \
  --platform linux \
  --binary "$binary" \
  --output-dir dist \
  --package-stem "$DEV_STEM" \
  --notes "$metadata_dir/DEV-BUILD.txt"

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

# Même allowlist que build_mode.rs. La branche source fait foi, y compris
# pour une PR : sa branche cible ne désactive pas le mode admin.
branch_allows_total_edit() {
  local branch=$1
  local prefix suffix component
  local components=()
  if [[ "$branch" == 'develop' ]]; then
    return 0
  fi
  if [[ "$branch" == feature/* ]]; then
    prefix='feature/'
  elif [[ "$branch" == release/* ]]; then
    prefix='release/'
  else
    return 1
  fi
  suffix=${branch#"$prefix"}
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
  curl ca-certificates coreutils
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

for tool in python3 curl glslangValidator pkg-config base64 sha256sum; do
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

# Prépare les ressources audio et résout le lock dans ce workspace jetable.
shopt -s nullglob
encoded_sounds=(assets/sounds/*.b64)
if [[ ${#encoded_sounds[@]} -ne 4 ]]; then
  printf 'Quatre sources audio Base64 sont attendues, %s trouvées.\n' \
    "${#encoded_sounds[@]}" >&2
  exit 1
fi
for f in "${encoded_sounds[@]}"; do
  base64 -d "$f" > "${f%.b64}"
done
sha256sum -c <<'EOF'
7fbfb0d15bade85ef4c4134a6737a6266ca258d3fde6ca41cdac70c56456b179  assets/sounds/homm3-levelup.wav
784bd1d8d2c8a1b41293730d6bcab9f6ec3602d2b8f326582220e3be0b0f92d6  assets/sounds/win-battle.mp3
4002be441d8eeae421d1405f21e528ed1095796889f677e276347647c121ffec  assets/sounds/win-scenario.mp3
e03a9539dfa40f63d37f71a8cef7820279fde67a61a05ec87731b9de8611c351  assets/sounds/Alarme-3x-atelier.wav
EOF
cargo metadata --locked --format-version 1 > /dev/null

cargo fmt --all -- --check
python3 scripts/check_render_shaders.py
python3 scripts/check_input_access_packaging.py
python3 -m py_compile \
  scripts/package_test_release.py \
  scripts/check_render_shaders.py \
  scripts/check_input_access_packaging.py \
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
grep -F -- "--allow-total-edit" "$metadata_dir/help.txt"
if "$binary" --allow-total-edit --data-dir \
  > "$metadata_dir/admin-probe.txt" 2>&1; then
  printf 'Mode admin accepté sans chemin de dossier.\n' >&2
  exit 1
fi
grep -F -- "--data-dir attend un chemin" "$metadata_dir/admin-probe.txt"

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
    printf 'Mode test des totaux compilé pour %s, avec capture et dossier neuf :\n' "$DEV_BRANCH"
    printf '  TEST_DIR="$(mktemp -d /tmp/iwd-badges-admin.XXXXXX)"\n'
    printf '  ./iwd-clicker-counter --window-backend x11 --data-dir "$TEST_DIR" --allow-total-edit\n'
    printf 'Saisir le total dans Options puis Appliquer. La capture reste active partout.\n'
    printf 'Chaque clic, y compris Appliquer ou la fermeture, est compté une seule fois.\n'
    printf 'Conserver TEST_DIR pour le test de persistance. Ne jamais copier la sauvegarde réelle.\n'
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

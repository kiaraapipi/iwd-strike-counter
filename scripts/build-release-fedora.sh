#!/usr/bin/env bash
# Compile et package le commit exact d'une candidate release dans Fedora 45.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

for name in RELEASE_COMMIT RELEASE_STEM; do
  if [[ -z "${!name:-}" ]]; then
    printf 'Variable obligatoire absente : %s\n' "$name" >&2
    exit 1
  fi
done

if [[ ! "$RELEASE_COMMIT" =~ ^[0-9a-f]{40}$ ]]; then
  printf 'Commit Git complet invalide : %s\n' "$RELEASE_COMMIT" >&2
  exit 1
fi
if [[ "$RELEASE_STEM" != *-linux-fedora45-x86_64 ]]; then
  printf 'Nom de paquet Fedora 45 invalide : %s\n' "$RELEASE_STEM" >&2
  exit 1
fi

version=$(tr -d '\r\n' < PACKAGE_VERSION)
cargo_version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1 | tr -d '\r')
if [[ -z "$version" || "$cargo_version" != "${version}.0" ]]; then
  printf 'Versions incohérentes : PACKAGE_VERSION=%s, Cargo.toml=%s\n' \
    "$version" "$cargo_version" >&2
  exit 1
fi
expected_stem="iwd-strike-counter-${version}-linux-fedora45-x86_64"
if [[ "$RELEASE_STEM" != "$expected_stem" ]]; then
  printf 'Nom de paquet inattendu : %s au lieu de %s\n' \
    "$RELEASE_STEM" "$expected_stem" >&2
  exit 1
fi

# Le conteneur est jetable : les dépendances ne sont pas installées sur l'hôte.
packages=(
  gcc git python3 glslang pkgconf-pkg-config dbus-devel alsa-lib-devel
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

for tool in python3 curl glslangValidator pkg-config git base64 sha256sum; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    printf 'Outil requis absent après installation : %s\n' "$tool" >&2
    exit 1
  fi
done

actual_commit=$(git -c safe.directory="$root" rev-parse HEAD)
if [[ "$actual_commit" != "$RELEASE_COMMIT" ]]; then
  printf 'Commit packagé incorrect : %s au lieu de %s\n' \
    "$actual_commit" "$RELEASE_COMMIT" >&2
  exit 1
fi

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export PATH="$CARGO_HOME/bin:$PATH"
if ! command -v rustup >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
    sh -s -- -y --profile minimal --default-toolchain stable --no-modify-path
fi
rustup toolchain install stable --profile minimal
rustup toolchain install 1.75.0 --profile minimal
rustup component add clippy rustfmt --toolchain stable
rustup component add clippy rustfmt --toolchain 1.75.0
rustup default stable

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
4257200e0b2e5f043d3e3af29c97534ad7b7d9939e1abe6ba2c6a7f07e8fbd15  assets/sounds/softer-danger-alarm.mp3
EOF
cargo metadata --locked --format-version 1 > /dev/null

cargo fmt --all -- --check
python3 scripts/check_render_shaders.py
python3 -m py_compile \
  scripts/package_test_release.py \
  scripts/check_render_shaders.py \
  scripts/check_msrv_metadata.py
bash -n \
  scripts/build-bazzite.sh \
  scripts/build-feature-fedora.sh \
  scripts/build-release-fedora.sh \
  scripts/measure-process.sh \
  scripts/install-input-access.sh \
  scripts/uninstall-input-access.sh
cargo test --all-targets --locked
cargo clippy --all-targets --locked -- -D warnings

metadata_dir="$PWD/target/release-package"
mkdir -p "$metadata_dir"
cargo +1.75.0 metadata --locked --format-version 1 \
  > "$metadata_dir/msrv-metadata.json"
python3 scripts/check_msrv_metadata.py \
  "$metadata_dir/msrv-metadata.json" --fail
cargo +1.75.0 test --all-targets --locked
cargo +1.75.0 build --release --locked

# Recompile avec stable après les checks MSRV : c'est ce binaire qui est packagé.
cargo build --release --locked
binary=target/release/iwd-clicker-counter
"$binary" --help | tee "$metadata_dir/help.txt"
grep -F "iWD Strike Counter ${version}" "$metadata_dir/help.txt"
grep -F "300, 5 min" "$metadata_dir/help.txt"
if grep -F -- "--allow-total-edit" "$metadata_dir/help.txt"; then
  printf 'Mode admin présent dans le packaging Fedora de release.\n' >&2
  exit 1
fi
if "$binary" --allow-total-edit --data-dir "$metadata_dir/forbidden-admin" --help \
  > "$metadata_dir/forbidden-admin.txt" 2>&1; then
  printf 'Mode admin accepté dans le packaging Fedora de release.\n' >&2
  exit 1
fi
grep -F 'allow-total-edit est' "$metadata_dir/forbidden-admin.txt"

notes="$metadata_dir/RELEASE-NOTES-${version}.md"
cp "RELEASE-NOTES-${version}.md" "$notes"
os_pretty=$(source /etc/os-release && printf '%s' "$PRETTY_NAME")
{
  printf '\n## Construction Fedora 45 de cette candidate\n\n'
  printf -- '- Commit exact vérifié : `%s`.\n' "$actual_commit"
  printf -- '- Environnement : %s, via GitHub Actions.\n' "$os_pretty"
  printf -- '- Compilateur du binaire packagé : `%s`.\n' "$(rustc --version)"
  printf -- '- Toolchain MSRV vérifiée : `%s`.\n' "$(rustc +1.75.0 --version)"
  printf -- '- Archive : `%s.zip`.\n' "$RELEASE_STEM"
  printf '\nCette construction automatisée ne valide ni le GPU physique, ni le rendu visuel, ni la capture réelle, ni le positionnement, ni le toujours-au-dessus, ni la sortie audio, ni les ressources sur la machine cible.\n\n'
  printf 'Dépendances dynamiques relevées dans le conteneur de construction :\n'
  printf 'Elles ne constituent pas un diagnostic des bibliothèques du PC cible.\n\n'
  ldd "$binary"
  printf '\nÉtat du workspace après préparation et compilation :\n\n```text\n'
  git -c safe.directory="$root" status --short
  printf '```\n'
} >> "$notes"

python3 scripts/package_test_release.py \
  --version "$version" \
  --platform linux \
  --binary "$binary" \
  --output-dir dist \
  --package-stem "$RELEASE_STEM" \
  --notes "$notes"

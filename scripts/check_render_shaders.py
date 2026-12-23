#!/usr/bin/env python3
"""Extrait et valide les shaders OpenGL 3.30 embarqués dans rendering.rs."""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

SHADERS = {
    "COVER_VERTEX_SHADER": "vert",
    "COVER_FRAGMENT_SHADER": "frag",
    "FULLSCREEN_VERTEX_SHADER": "vert",
    "BLUR_FRAGMENT_SHADER": "frag",
}


def extract_shaders(source: str) -> dict[str, str]:
    shaders: dict[str, str] = {}
    for name in SHADERS:
        match = re.search(
            rf"const {name}: &str = r#\"(.*?)\"#;", source, flags=re.DOTALL
        )
        if not match:
            raise RuntimeError(f"Shader Rust introuvable : {name}")
        shaders[name] = "#version 330 core\n" + match.group(1)
    return shaders


def check_blur_weights(source: str) -> None:
    match = re.search(
        r"WEIGHTS\[17\] = float\[17\]\((.*?)\);", source, flags=re.DOTALL
    )
    if not match:
        raise RuntimeError("Table de poids du flou introuvable")
    weights = [float(value) for value in re.findall(r"\d+\.\d+", match.group(1))]
    if len(weights) != 17:
        raise RuntimeError(f"17 poids attendus, {len(weights)} trouvés")
    if any(weight <= 0.0 for weight in weights):
        raise RuntimeError("Tous les poids gaussiens doivent être strictement positifs")
    if weights != list(reversed(weights)):
        raise RuntimeError("Les poids gaussiens doivent être symétriques")
    total = sum(weights)
    if abs(total - 1.0) > 0.000001:
        raise RuntimeError(f"Les poids du flou totalisent {total}, pas 1.0")
    print(f"Poids gaussiens : 17 taps, symétriques, somme = {total:.9f}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--source",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "src" / "rendering.rs",
    )
    parser.add_argument(
        "--skip-glslang",
        action="store_true",
        help="Vérifie l'extraction et les poids sans compilateur GLSL",
    )
    args = parser.parse_args()
    source = args.source.read_text(encoding="utf-8")
    shaders = extract_shaders(source)
    check_blur_weights(source)

    if args.skip_glslang:
        print("Validation glslang ignorée à la demande ; extraction Rust/GLSL valide.")
        return
    executable = shutil.which("glslangValidator")
    if not executable:
        raise RuntimeError(
            "glslangValidator est requis (paquet glslang sous Fedora, "
            "glslang-tools sous Ubuntu/Debian)"
        )

    with tempfile.TemporaryDirectory(prefix="iwd-v03-shaders-") as directory:
        root = Path(directory)
        for name, stage in SHADERS.items():
            path = root / f"{name}.{stage}"
            path.write_text(shaders[name], encoding="utf-8")
            result = subprocess.run(
                [executable, "-S", stage, str(path)],
                check=False,
                capture_output=True,
                text=True,
            )
            if result.returncode != 0:
                print(result.stdout)
                print(result.stderr)
                raise RuntimeError(f"Échec GLSL pour {name}")
            print(f"GLSL 3.30 valide : {name} ({stage})")


if __name__ == "__main__":
    main()

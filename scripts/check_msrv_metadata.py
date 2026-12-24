#!/usr/bin/env python3
"""Signale les dépendances déclarées incompatibles avec Rust 1.75."""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path


def version_tuple(text: str | None) -> tuple[int, int, int]:
    parts = [int(value) for value in re.findall(r"\d+", text or "")]
    return tuple((parts + [0, 0, 0])[:3])


def incompatible_packages(metadata: dict) -> list[dict[str, str]]:
    problems = []
    for package in metadata.get("packages", []):
        reasons = []
        edition = package.get("edition")
        rust_version = package.get("rust_version")
        if edition and int(edition) >= 2024:
            reasons.append(f"edition {edition}")
        if rust_version and version_tuple(rust_version) > (1, 75, 0):
            reasons.append(f"rust-version {rust_version}")
        if reasons:
            problems.append(
                {
                    "name": package["name"],
                    "version": package["version"],
                    "reason": ", ".join(reasons),
                }
            )
    return sorted(problems, key=lambda problem: (problem["name"], problem["version"]))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("metadata", type=Path)
    parser.add_argument(
        "--fail",
        action="store_true",
        help="Retourne une erreur si une incompatibilité déclarée est trouvée",
    )
    args = parser.parse_args()
    metadata = json.loads(args.metadata.read_text(encoding="utf-8"))
    problems = incompatible_packages(metadata)
    print(f"Dépendances déclarées incompatibles avec Rust 1.75 : {len(problems)}")
    for problem in problems:
        print(f"{problem['name']} {problem['version']}: {problem['reason']}")
    if args.fail and problems:
        raise SystemExit(1)


if __name__ == "__main__":
    main()

"""Fail if runtime code still sends anything to the upstream Freefall author."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCAN = [
    ROOT / "src" / "airborne",
    ROOT / "app" / "Sources",
    ROOT / "clients" / "core" / "src",
    ROOT / "clients" / "windows" / "src",
    ROOT / "clients" / "windows" / "packaging",
    ROOT / "clients" / "linux" / "src",
    ROOT / "docs" / "install.sh",
    ROOT / "scripts" / "windows-start.ps1",
]
FORBIDDEN = (
    "walidboulanouar",
    "freefall.run",
    "github.io/freefall",
)
# Runtime calls that leave the machine. User content goes only to the chosen AI.
RUNTIME = {
    "src/airborne/update.py": "GitHub releases for DevanshPatel5388/Airborne only",
    "docs/install.sh": "GitHub releases for DevanshPatel5388/Airborne only",
    "src/airborne/audio/local_speech.py": "Hugging Face speech-model download, no screen or voice",
    "src/airborne/catalog.py": "OpenRouter or Vercel model list, no key and no screen",
}


def files() -> list[Path]:
    found: list[Path] = []
    for item in SCAN:
        if item.is_file():
            found.append(item)
        elif item.exists():
            found.extend(path for path in item.rglob("*") if path.is_file())
    return found


def main() -> int:
    problems: list[str] = []
    for path in files():
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        rel = path.relative_to(ROOT).as_posix()
        for needle in FORBIDDEN:
            if needle in text:
                problems.append(f"{rel}: still names {needle}")
    feed = (ROOT / "src" / "airborne" / "update.py").read_text(encoding="utf-8")
    installer = (ROOT / "docs" / "install.sh").read_text(encoding="utf-8")
    if 'FEED_REPO = "DevanshPatel5388/Airborne"' not in feed:
        problems.append("update feed is not DevanshPatel5388/Airborne")
    if "REPO='DevanshPatel5388/Airborne'" not in installer:
        problems.append("installer repo is not DevanshPatel5388/Airborne")
    print("runtime destinations:")
    for path, detail in RUNTIME.items():
        print(f"  {path}: {detail}")
    print("  chosen AI provider: screen, task text, and voice when you select it")
    print("  loopback: local brain only")
    if problems:
        print("audit failed:")
        for line in problems:
            print(f"  {line}")
        return 1
    print("audit clean: no Walid destination in runtime code")
    return 0


if __name__ == "__main__":
    sys.exit(main())

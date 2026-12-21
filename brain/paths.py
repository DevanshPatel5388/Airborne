"""Local data folders. Secrets never live in these paths."""

from __future__ import annotations

import os
import sys
from pathlib import Path


def data_dir() -> Path:
    """Return the per-user Airborne data directory."""

    override = os.environ.get("AIRBORNE_DATA_DIR")
    if override:
        path = Path(override)
    elif sys.platform == "win32":
        root = os.environ.get("APPDATA") or str(Path.home() / "AppData" / "Roaming")
        path = Path(root) / "Airborne"
    elif sys.platform == "darwin":
        path = Path.home() / "Library" / "Application Support" / "Airborne"
    else:
        path = Path.home() / ".local" / "share" / "Airborne"
    path.mkdir(parents=True, exist_ok=True)
    return path


def logs_dir() -> Path:
    """Return the local JSONL log directory."""

    path = data_dir() / "logs"
    path.mkdir(parents=True, exist_ok=True)
    return path


def notes_dir() -> Path:
    """Return the per-app notes directory."""

    path = data_dir() / "notes"
    path.mkdir(parents=True, exist_ok=True)
    return path


def sent_log_path() -> Path:
    """Return the What-was-sent audit log path."""

    return logs_dir() / "what-was-sent.jsonl"


def timing_log_path() -> Path:
    """Return the timing log path."""

    return logs_dir() / "timing.jsonl"

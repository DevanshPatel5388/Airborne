"""Keep local logs within a size and age bound."""

from __future__ import annotations

import time
from pathlib import Path

MAX_BYTES = 1_000_000
MAX_AGE_SECONDS = 24 * 3600

def rotate_if_needed(path: Path, *, now: float | None = None) -> None:
    """Trim ``path`` when it is too large or older than the retention window."""

    if not path.exists():
        return
    stamp = now if now is not None else time.time()
    age = stamp - path.stat().st_mtime
    if path.stat().st_size <= MAX_BYTES and age <= MAX_AGE_SECONDS:
        return
    kept = path.read_text(encoding="utf-8").splitlines()[-200:]
    path.write_text("\n".join(kept) + ("\n" if kept else ""), encoding="utf-8")

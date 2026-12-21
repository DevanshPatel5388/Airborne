"""Timing logs in local JSONL."""

from __future__ import annotations

import json
import time
from pathlib import Path

from brain.paths import timing_log_path


class TimingLog:
    """Records observation, inference, dispatch, and feedback clocks."""

    def __init__(self, path: Path | None = None) -> None:
        self.path = path or timing_log_path()

    def write(self, action: str, **clocks: float) -> None:
        entry = {"ts": time.time(), "action": action, **clocks}
        self.path.parent.mkdir(parents=True, exist_ok=True)
        with self.path.open("a", encoding="utf-8") as handle:
            handle.write(json.dumps(entry) + "\n")


def replay(path: Path | None = None) -> str:
    """Return a text table of timing rows."""

    log_path = path or timing_log_path()
    if not log_path.exists():
        return "No timing logs yet."
    lines = ["action  observe  infer  dispatch  feedback  saved"]
    saved_total = 0
    for raw in log_path.read_text(encoding="utf-8").splitlines():
        row = json.loads(raw)
        saved = int(row.get("saved", 0) or 0)
        saved_total += saved
        lines.append(
            f"{row.get('action', '?'):<8} "
            f"{row.get('observe_ms', 0):>7} "
            f"{row.get('infer_ms', 0):>6} "
            f"{row.get('dispatch_ms', 0):>9} "
            f"{row.get('feedback_ms', 0):>9} "
            f"{saved:>6}"
        )
    lines.append(f"saved {saved_total} requests")
    return "\n".join(lines)

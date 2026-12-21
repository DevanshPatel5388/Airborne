"""Shared pause flag. CLI, brain, and shell all honour the same local file."""

from __future__ import annotations

import threading
import time

from brain.paths import data_dir


def pause_path():
    """Return the shared pause file path."""

    return data_dir() / "paused"


class PauseSwitch:
    """Instant pause/resume used by the brain, shell, and CLI."""

    def __init__(self, *, shared: bool = True) -> None:
        self.shared = shared
        self._paused = threading.Event()
        self.changed_at = time.monotonic()

    def pause(self) -> None:
        self._paused.set()
        self.changed_at = time.monotonic()
        if self.shared:
            pause_path().write_text("1", encoding="utf-8")

    def resume(self) -> None:
        self._paused.clear()
        self.changed_at = time.monotonic()
        path = pause_path()
        if self.shared and path.exists():
            path.unlink()

    def toggle(self) -> bool:
        if self.paused():
            self.resume()
        else:
            self.pause()
        return self.paused()

    def paused(self) -> bool:
        if self._paused.is_set():
            return True
        if self.shared and pause_path().exists():
            return True
        return False

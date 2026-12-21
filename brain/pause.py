"""Process-local pause flag. The shell owns the hotkey; the brain honours it."""

from __future__ import annotations

import threading
import time


class PauseSwitch:
    """Instant pause/resume used by the brain and tests."""

    def __init__(self) -> None:
        self._paused = threading.Event()
        self.changed_at = time.monotonic()

    def pause(self) -> None:
        self._paused.set()
        self.changed_at = time.monotonic()

    def resume(self) -> None:
        self._paused.clear()
        self.changed_at = time.monotonic()

    def toggle(self) -> bool:
        if self.paused():
            self.resume()
        else:
            self.pause()
        return self.paused()

    def paused(self) -> bool:
        return self._paused.is_set()

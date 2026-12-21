"""Pause hotkey lives in the shell process so it works if the brain hangs."""

from __future__ import annotations

import time
from dataclasses import dataclass, field


@dataclass
class ShellPause:
    """Stops capture, mic, and actions within the shell process."""

    paused: bool = False
    capture_on: bool = True
    mic_on: bool = False
    pending_frames: list[bytes] = field(default_factory=list)
    pending_audio: list[bytes] = field(default_factory=list)
    last_toggle_ms: float = 0.0

    def toggle(self) -> bool:
        """Toggle PAUSED. Must complete well under 100 ms of local work."""

        started = time.perf_counter()
        self.paused = not self.paused
        if self.paused:
            self.capture_on = False
            self.mic_on = False
            self.pending_frames.clear()
            self.pending_audio.clear()
        else:
            self.capture_on = True
        self.last_toggle_ms = (time.perf_counter() - started) * 1000
        return self.paused

    def badge(self) -> str:
        if self.paused:
            return "Paused: Airborne can't see you"
        return ""

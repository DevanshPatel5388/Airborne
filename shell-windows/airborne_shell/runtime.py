"""Shell runtime used by the tray app and tests."""

from __future__ import annotations

from airborne_shell.capture import CaptureBackend
from airborne_shell.executor import Executor
from airborne_shell.keshav import describe
from airborne_shell.pause import ShellPause


class ShellRuntime:
    """Coordinates pause, capture, Keshav state, and the executor."""

    def __init__(self, mode: str = "dry-run") -> None:
        self.pause = ShellPause()
        self.capture = CaptureBackend()
        self.executor = Executor(mode=mode)
        self.state = "idle"
        self.esc_times: list[float] = []

    def toggle_pause(self) -> str:
        paused = self.pause.toggle()
        self.state = "paused" if paused else "idle"
        return self.pause.badge()

    def grab(self, frame: bytes | None = None) -> bytes | None:
        return self.capture.grab(enabled=self.pause.capture_on, frame=frame)

    def act(self, command: str) -> str:
        if self.pause.paused:
            self.state = "paused"
            return "paused"
        self.state = "working"
        result = self.executor.run(command, paused=False)
        self.state = "done"
        return result

    def esc(self, now: float) -> bool:
        """Return True if Esc was pressed twice within one second."""

        self.esc_times = [stamp for stamp in self.esc_times if now - stamp <= 1.0]
        self.esc_times.append(now)
        if len(self.esc_times) >= 2:
            self.executor.kill()
            self.state = "idle"
            self.esc_times.clear()
            return True
        return False

    def hover(self) -> str:
        return describe(self.state)

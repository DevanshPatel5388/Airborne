"""Shell runtime used by the tray app and tests."""

from __future__ import annotations

from brain.privacy.blocklist import load_blocklist, matches_blocklist
from brain.privacy.fields import is_secure_field
from brain.privacy.pipeline import filter_payload
from brain.privacy.types import AccessibleNode, FrameInput

from airborne_shell.capture import CaptureBackend
from airborne_shell.executor import Executor
from airborne_shell.keshav import describe
from airborne_shell.pause import ShellPause


class ShellRuntime:
    """Coordinates pause, capture, Keshav state, and the executor."""

    def __init__(self, mode: str = "dry-run", *, live: bool = False) -> None:
        self.pause = ShellPause()
        self.capture = CaptureBackend()
        self.executor = Executor(mode=mode, live=live)
        self.state = "idle"
        self.esc_times: list[float] = []
        self.auto_pause = True
        self.last_safe_frame: bytes | None = None

    def toggle_pause(self) -> str:
        paused = self.pause.toggle()
        self.state = "paused" if paused else "idle"
        return self.pause.badge()

    def grab(
        self,
        frame: bytes | None = None,
        *,
        window_title: str = "",
        app_name: str = "",
        url: str = "",
        nodes: list[AccessibleNode] | None = None,
    ) -> bytes | None:
        raw = self.capture.grab(enabled=self.pause.capture_on, frame=frame)
        if raw is None:
            return None
        nodes = nodes or []
        if self.auto_pause and (
            any(is_secure_field(node) for node in nodes)
            or matches_blocklist(
                load_blocklist(),
                window_title=window_title,
                app_name=app_name,
                url=url,
            )
        ):
            if not self.pause.paused:
                self.toggle_pause()
            return None
        filtered = filter_payload(
            FrameInput(
                image_png=raw,
                window_title=window_title,
                app_name=app_name,
                url=url,
                nodes=nodes,
                ocr_spans=[],
            ),
            run_ocr=False,
        )
        self.last_safe_frame = filtered.image_png
        return filtered.image_png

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

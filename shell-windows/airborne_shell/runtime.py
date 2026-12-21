"""Shell runtime used by the tray app and tests."""

from __future__ import annotations

from brain.pause import PauseSwitch
from brain.privacy.blocklist import load_blocklist, matches_blocklist
from brain.privacy.fields import is_secure_field
from brain.privacy.pipeline import filter_payload
from brain.privacy.types import AccessibleNode, FrameInput
from brain.safety.resolve_then_classify import resolve_then_classify

from airborne_shell.a11y import snapshot as a11y_snapshot
from airborne_shell.capture import CaptureBackend, grab_windows
from airborne_shell.desktop import snapshot as desktop_snapshot
from airborne_shell.executor import Executor
from airborne_shell.keshav import describe
from airborne_shell.pause import ShellPause


class ShellRuntime:
    """Coordinates pause, capture, Keshav state, and the executor."""

    def __init__(self, mode: str = "dry-run", *, live: bool = False) -> None:
        self.pause = ShellPause()
        self.shared_pause = PauseSwitch()
        self.capture = CaptureBackend()
        self.executor = Executor(mode=mode, live=live)
        self.live = live
        self.state = "idle"
        self.esc_times: list[float] = []
        self.auto_pause = True
        self.last_safe_frame: bytes | None = None
        self.pending_confirm: str | None = None
        self.last_scroll: str | None = None
        self.live_talk = False
        self.private_mode = False
        self.quota_used_up = False
        self.last_nodes: list[AccessibleNode] = []
        self.last_window_title = ""
        self.last_image: bytes | None = None
        self.last_transcript = ""
        self.running = True

    def toggle_private_mode(self) -> None:
        """Ctrl+Alt+M: keep capture inside the focused app."""

        self.private_mode = not self.private_mode

    def set_live_talk(self, enabled: bool) -> None:
        self.live_talk = enabled
        self.state = "listening" if enabled else "idle"

    def set_mode(self, mode: str) -> None:
        if mode in {"dry-run", "background", "drive", "guide"}:
            self.executor.mode = mode

    def sync_pause(self) -> None:
        if self.shared_pause.paused() and not self.pause.paused:
            self.toggle_pause()
        if not self.shared_pause.paused() and self.pause.paused:
            self.toggle_pause()

    def toggle_pause(self) -> str:
        paused = self.pause.toggle()
        if paused:
            self.shared_pause.pause()
            self._cancel_requests()
        else:
            self.shared_pause.resume()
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
        self.sync_pause()
        desktop = desktop_snapshot()
        window_title = window_title or desktop.window.title
        app_name = app_name or desktop.window.app_name
        if nodes is None:
            nodes = a11y_snapshot() if self.live else []
        if frame is None and self.live:
            try:
                frame = grab_windows(crop=desktop.window.bounds)
            except Exception:
                frame = None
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
                windows=desktop.windows,
            ),
            run_ocr=True,
        )
        self.last_safe_frame = filtered.image_png
        self.last_nodes = list(nodes)
        self.last_window_title = window_title
        self.last_image = filtered.image_png
        self.executor.nodes = list(nodes)
        return filtered.image_png

    def act(self, command: str, *, approved: bool = False) -> str:
        self.sync_pause()
        if self.pause.paused:
            self.state = "paused"
            return "paused"
        if command in {"again", "a little more"} and self.last_scroll:
            command = self.last_scroll
        resolved = resolve_then_classify(
            command,
            self.last_nodes,
            window_title=self.last_window_title,
            image_png=self.last_image,
        )
        command = resolved.command
        decision = resolved.decision
        if decision.verdict == "block":
            self.state = "error"
            return "block"
        if decision.verdict == "confirm" and not approved:
            self.pending_confirm = command
            self.state = "thinking"
            return "confirm"
        self.pending_confirm = None
        self.state = "working"
        result = self.executor.run(command, paused=False, approved=approved)
        if command.startswith("scroll"):
            self.last_scroll = command
        self.state = "done"
        return result

    def approve(self) -> str:
        if not self.pending_confirm:
            return "idle"
        command = self.pending_confirm
        return self.act(command, approved=True)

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

    def _cancel_requests(self) -> None:
        host = getattr(self, "brain_host", None)
        server = getattr(host, "server", None)
        provider = getattr(getattr(server, "session", None), "provider", None)
        guard = getattr(provider, "guard", None)
        if guard is None:
            return
        try:
            guard.close()
            guard.reopen()
        except Exception:
            return

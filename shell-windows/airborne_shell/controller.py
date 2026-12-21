"""Shared actions for the window, tray, and hotkeys."""

from __future__ import annotations

from airborne_shell.loop import _connect, handle_user_text, send_talk
from airborne_shell.runtime import ShellRuntime
from airborne_shell.task import TaskRun, continue_plan, run_planned_task
from airborne_shell.voice import HoldRecorder, record_seconds


class ShellController:
    """One place for Start, Pause, Stop, mode, talk, and approval."""

    def __init__(self, runtime: ShellRuntime) -> None:
        self.runtime = runtime
        self.last_run = TaskRun()
        self.last_transcript = ""
        self.events: list[str] = []
        self.drive_notice_seen = False
        self.last_error = ""
        self.last_fix = ""
        self.requests_used = 0
        self.recorder = HoldRecorder()

    def start_task(self, text: str) -> TaskRun:
        """Plan and run ``text`` through the same path as a spoken task."""

        self.runtime.state = "thinking"
        link = _connect()
        try:
            self.last_run = run_planned_task(self.runtime, text, link)
        except Exception as exc:
            detail = str(exc).lower()
            if "401" in detail or "403" in detail or "api key" in detail:
                self._fail("invalid_key")
            else:
                self._fail("offline")
            self.last_run = TaskRun(stop_reason="error", transcript=text)
        finally:
            if link is not None:
                link.close()
        self.last_transcript = text
        self.events.append(f"Task: {text}")
        self.events = self.events[-50:]
        if self.last_run.stop_reason == "needs approval":
            self.runtime.state = "thinking"
        elif self.last_run.stop_reason == "blocked":
            self.runtime.state = "error"
        elif self.last_run.stop_reason == "done":
            self.runtime.state = "done"
        elif self.last_run.stop_reason == "brain unavailable":
            self._fail("offline")
        if any("Free quota used up" in step.command for step in self.last_run.steps):
            self.runtime.quota_used_up = True
            self._fail("quota")
        self.requests_used += 1
        return self.last_run

    def toggle_pause(self) -> str:
        """Pause or resume capture, audio, and commands."""

        badge = self.runtime.toggle_pause()
        if self.runtime.pause.paused:
            self.recorder.stop()
        return badge

    def stop_task(self) -> None:
        """Esc-twice / Stop: drop the current task."""

        self.runtime.executor.kill()
        self.runtime.pending_confirm = None
        self.runtime.state = "idle"
        self.last_run.remaining = []
        self.events.append("Stopped")

    def set_mode(self, mode: str) -> bool:
        """Switch mode. Returns True when Drive needs its one-time notice."""

        self.runtime.set_mode(mode)
        if mode == "drive" and not self.drive_notice_seen:
            return True
        return False

    def accept_drive_notice(self) -> None:
        self.drive_notice_seen = True

    def approve(self) -> str:
        command = self.runtime.pending_confirm
        result = self.runtime.approve()
        if command:
            for step in self.last_run.steps:
                if step.command == command and step.status == "waiting":
                    step.status = "done"
                    step.verdict = "safe"
        if self.last_run.remaining:
            continue_plan(self.runtime, self.last_run, self.last_run.remaining)
            if self.last_run.stop_reason == "done":
                self.runtime.state = "done"
        self.events.append("Allowed once")
        return result

    def deny(self) -> None:
        self.runtime.pending_confirm = None
        self.runtime.state = "idle"
        self.events.append("Denied")

    def talk_start(self) -> None:
        """Begin hold-to-talk capture."""

        self.runtime.state = "listening"
        self.recorder.start()

    def talk(self, audio: bytes | None = None) -> str:
        """Hold-to-talk: transcribe and start the task."""

        self.runtime.state = "listening"
        if audio is not None:
            clip = audio
        else:
            clip = self.recorder.stop() or record_seconds(2.5)
        link = _connect()
        try:
            result = send_talk(self.runtime, clip, link)
        finally:
            if link is not None:
                link.close()
        spoken = getattr(self.runtime, "last_transcript", "") or ""
        if spoken:
            self.last_transcript = spoken
        elif result not in {"idle", "paused", "confirm", "block", "done"}:
            self.last_transcript = result
        return result

    def remember(self, name: str) -> TaskRun:
        """Save the last confirmed task as a skill. Replay uses zero AI calls."""

        return self.start_task(f"remember this as {name}")

    def _fail(self, kind: str) -> None:
        from brain.friendly import friendly_error

        self.last_error, self.last_fix = friendly_error(kind)
        self.runtime.state = "quota" if kind == "quota" else "error"

    def submit_text(self, text: str) -> str:
        """Typed fallback used by the older loop path."""

        return handle_user_text(self.runtime, text, _connect())

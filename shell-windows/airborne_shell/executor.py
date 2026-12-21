"""Execute one command line according to the current mode and safety gate."""

from __future__ import annotations

from dataclasses import dataclass, field

from brain.safety.gate import classify


@dataclass
class Executor:
    """Dry-run by default. Drive mode uses the real mouse and keyboard on Windows."""

    mode: str = "dry-run"
    actions: list[str] = field(default_factory=list)
    held_keys: list[str] = field(default_factory=list)
    live: bool = False

    def run(self, command: str, *, paused: bool, approved: bool = False) -> str:
        if paused:
            return "paused"
        decision = classify(command)
        if decision.verdict == "block":
            self.actions.append(f"block:{command}")
            return "block"
        if decision.verdict == "confirm" and not approved:
            self.actions.append(f"confirm:{command}")
            return "confirm"
        if self.mode in {"dry-run", "guide"}:
            self.actions.append(f"preview:{command}")
            return "preview"
        if self.mode == "background":
            self.actions.append(f"background:{command}")
            if self.live:
                _drive(command)
            return "background"
        self.actions.append(f"drive:{command}")
        if self.live:
            _drive(command)
        return "drive"

    def kill(self) -> None:
        """Esc-twice: drop held keys and stop."""

        self.held_keys.clear()
        self.actions.append("kill")
        if self.live:
            _release_all()


def _drive(command: str) -> None:
    parts = command.split()
    if not parts:
        return
    verb = parts[0]
    try:
        from pynput.keyboard import Controller as KeyController
        from pynput.mouse import Button
        from pynput.mouse import Controller as MouseController
    except Exception:
        return
    mouse = MouseController()
    keyboard = KeyController()
    if verb == "click":
        mouse.click(Button.left, 1)
    elif verb == "scroll" and len(parts) >= 5:
        mouse.scroll(int(parts[3]), int(parts[4]))
    elif verb == "press" and len(parts) >= 2:
        keyboard.press(parts[1])
        keyboard.release(parts[1])
    elif verb == "type":
        text = command.split(" ", 1)[1].strip().strip('"')
        keyboard.type(text)


def _release_all() -> None:
    try:
        from pynput.keyboard import Controller as KeyController
        from pynput.mouse import Button
        from pynput.mouse import Controller as MouseController

        MouseController().release(Button.left)
        KeyController()
    except Exception:
        return

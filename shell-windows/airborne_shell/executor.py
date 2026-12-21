"""Execute one command line according to the current mode and safety gate."""

from __future__ import annotations

import subprocess
import sys
from dataclasses import dataclass, field

from brain.privacy.types import AccessibleNode
from brain.safety.resolve_then_classify import resolve_then_classify


@dataclass
class Executor:
    """Dry-run by default. Drive mode uses the real mouse and keyboard on Windows."""

    mode: str = "dry-run"
    actions: list[str] = field(default_factory=list)
    held_keys: list[str] = field(default_factory=list)
    live: bool = False
    nodes: list[AccessibleNode] = field(default_factory=list)

    def run(self, command: str, *, paused: bool, approved: bool = False) -> str:
        if paused:
            return "paused"
        resolved = resolve_then_classify(command, self.nodes)
        command = resolved.command
        decision = resolved.decision
        if decision.verdict == "block":
            self.actions.append(f"block:{command}")
            return "block"
        if decision.verdict == "confirm" and not approved:
            self.actions.append(f"confirm:{command}")
            return "confirm"
        if self.mode == "dry-run":
            self.actions.append(f"preview:{command}")
            return "preview"
        if self.mode == "guide":
            self.actions.append(f"point:{command}")
            if self.live:
                _point(command)
            return "guide"
        if self.mode == "background":
            self.actions.append(f"background:{command}")
            if self.live:
                _background(command)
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


def _point(command: str) -> None:
    """Guide mode moves the pointer and does not click or type."""

    parts = command.split()
    if len(parts) < 3 or parts[0] not in {"click", "double", "right", "move", "point"}:
        return
    try:
        from pynput.mouse import Controller as MouseController

        MouseController().position = (int(parts[1]), int(parts[2]))
    except Exception:
        return


def _background(command: str) -> None:
    """Act without taking the foreground when the control can be invoked."""

    if command.split()[:1] in (["open"], ["switch"], ["close"]):
        _drive(command)
        return
    label = ""
    if '"' in command:
        label = command.split('"', 2)[1]
    if label and _invoke_named(label):
        return
    _drive(command)


def _invoke_named(label: str) -> bool:
    try:
        from pywinauto import Desktop
    except Exception:
        return False
    try:
        window = Desktop(backend="uia").get_active()
        control = window.child_window(title=label)
        control.invoke()
        return True
    except Exception:
        return False


def _drive(command: str) -> None:
    parts = command.split()
    if not parts:
        return
    verb = parts[0]
    if verb in {"open", "close", "switch"}:
        _open_target(command.split(" ", 1)[1].strip().strip('"'))
        return
    try:
        from pynput.keyboard import Controller as KeyController
        from pynput.keyboard import Key
        from pynput.mouse import Button
        from pynput.mouse import Controller as MouseController
    except Exception:
        return
    mouse = MouseController()
    keyboard = KeyController()
    if verb == "move" and len(parts) >= 3:
        mouse.position = (int(parts[1]), int(parts[2]))
    elif verb == "click":
        if len(parts) >= 3:
            mouse.position = (int(parts[1]), int(parts[2]))
        mouse.click(Button.left, 1)
    elif verb == "double":
        if len(parts) >= 3:
            mouse.position = (int(parts[1]), int(parts[2]))
        mouse.click(Button.left, 2)
    elif verb == "right":
        if len(parts) >= 3:
            mouse.position = (int(parts[1]), int(parts[2]))
        mouse.click(Button.right, 1)
    elif verb == "scroll" and len(parts) >= 5:
        mouse.scroll(int(parts[3]), int(parts[4]))
    elif verb == "press" and len(parts) >= 2:
        _press_combo(keyboard, Key, parts[1])
    elif verb == "type":
        text = command.split(" ", 1)[1].strip().strip('"')
        keyboard.type(text)
    elif verb == "wait" and len(parts) >= 2:
        import time

        time.sleep(max(0, int(parts[1])) / 1000)
    elif verb == "drag" and len(parts) >= 5:
        mouse.position = (int(parts[1]), int(parts[2]))
        mouse.press(Button.left)
        mouse.position = (int(parts[3]), int(parts[4]))
        mouse.release(Button.left)


def _press_combo(keyboard: object, key_mod: object, combo: str) -> None:
    names = [part.strip() for part in combo.split("+") if part.strip()]
    keys = [_map_key(key_mod, name) for name in names]
    for key in keys:
        keyboard.press(key)
    for key in reversed(keys):
        keyboard.release(key)


def _map_key(key_mod: object, name: str) -> object:
    aliases = {
        "ctrl": "ctrl",
        "control": "ctrl",
        "alt": "alt",
        "shift": "shift",
        "tab": "tab",
        "enter": "enter",
        "return": "enter",
        "esc": "esc",
        "escape": "esc",
        "space": "space",
    }
    mapped = aliases.get(name.lower(), name)
    return getattr(key_mod, mapped, mapped)


def _open_target(target: str) -> None:
    if sys.platform != "win32" or not target:
        return
    subprocess.Popen(["cmd", "/c", "start", "", target], shell=False)


def _release_all() -> None:
    try:
        from pynput.keyboard import Controller as KeyController
        from pynput.mouse import Button
        from pynput.mouse import Controller as MouseController

        MouseController().release(Button.left)
        KeyController()
    except Exception:
        return

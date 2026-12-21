"""Print raw Windows key events. No brain, no network, no actions."""

from __future__ import annotations

import time
from collections.abc import Callable
from pathlib import Path

from brain.paths import data_dir

HELD_VK = {
    0x11: "ctrl",
    0xA2: "ctrl",
    0xA3: "ctrl",
    0x12: "alt",
    0xA4: "alt",
    0xA5: "alt",
    0x10: "shift",
    0xA0: "shift",
    0xA1: "shift",
}


def debug_log_path() -> Path:
    """Return the local hotkey debug log path."""

    return data_dir() / "hotkey-debug.txt"


def format_event(kind: str, key: object, held: set[str]) -> str:
    """Format one press or release line."""

    name = getattr(key, "name", None)
    char = getattr(key, "char", None)
    vk = getattr(key, "vk", None)
    held_text = ",".join(sorted(held))
    return (
        f"{kind} name={name or None} char={char!r} vk={vk if isinstance(vk, int) else None} "
        f"held=[{held_text}]"
    )


class DebugRecorder:
    """Record key events and the modifiers currently held."""

    def __init__(self) -> None:
        self.held: set[str] = set()
        self.lines: list[str] = []

    def press(self, key: object) -> str:
        """Record a key-down and return the log line."""

        self._hold(key, down=True)
        line = format_event("press", key, self.held)
        self.lines.append(line)
        return line

    def release(self, key: object) -> str:
        """Record a key-up and return the log line."""

        line = format_event("release", key, self.held)
        self._hold(key, down=False)
        self.lines.append(line)
        return line

    def _hold(self, key: object, *, down: bool) -> None:
        vk = getattr(key, "vk", None)
        label = HELD_VK.get(vk) if isinstance(vk, int) else None
        if label is None:
            name = str(getattr(key, "name", "") or "").lower()
            if name.startswith("ctrl"):
                label = "ctrl"
            elif name.startswith("alt"):
                label = "alt"
            elif name.startswith("shift"):
                label = "shift"
        if not label:
            return
        if down:
            self.held.add(label)
        else:
            self.held.discard(label)


def run_hotkey_debug(
    *,
    seconds: float = 20.0,
    printer: Callable[[str], None] | None = None,
) -> Path:
    """Listen for ``seconds`` and write every key event to the debug log."""

    emit = printer or print
    path = debug_log_path()
    recorder = DebugRecorder()
    emit("Press Ctrl+Space, then Esc twice")
    for left in range(3, 0, -1):
        emit(str(left))
        time.sleep(0.01 if seconds < 1 else 1)
    try:
        from pynput import keyboard
    except Exception as exc:
        emit(f"pynput unavailable: {exc}")
        path.write_text("\n".join(recorder.lines) + "\n", encoding="utf-8")
        return path

    def on_press(key: object) -> None:
        line = recorder.press(key)
        emit(line)
        _append(path, line)

    def on_release(key: object) -> None:
        line = recorder.release(key)
        emit(line)
        _append(path, line)

    path.write_text("", encoding="utf-8")
    listener = keyboard.Listener(on_press=on_press, on_release=on_release)
    listener.daemon = True
    listener.start()
    deadline = time.time() + max(0.05, seconds)
    try:
        while time.time() < deadline:
            time.sleep(0.05)
    finally:
        listener.stop()
    return path


def _append(path: Path, line: str) -> None:
    with path.open("a", encoding="utf-8") as handle:
        handle.write(line + "\n")

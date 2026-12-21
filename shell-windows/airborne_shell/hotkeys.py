"""Global hotkeys. Pause is handled in the shell process."""

from __future__ import annotations

import sys
import threading
import time
from collections.abc import Callable

VK_LETTERS = {code: chr(code).lower() for code in range(0x41, 0x5B)}
MODIFIERS = {
    "ctrl": {"ctrl", "ctrl_l", "ctrl_r"},
    "alt": {"alt", "alt_l", "alt_r", "alt_gr"},
    "shift": {"shift", "shift_l", "shift_r"},
}


def parse_hotkey(spec: str) -> frozenset[str]:
    """Parse a hotkey string such as ``ctrl+alt+p``."""

    parts = [part.strip().lower() for part in spec.replace(" ", "").split("+") if part.strip()]
    aliases = {"control": "ctrl", "escape": "esc"}
    return frozenset(aliases.get(part, part) for part in parts)


def normalize_key(key: object, listener: object | None = None) -> str:
    """Return a stable key name. Windows Ctrl+letter must use the virtual-key code."""

    vk = getattr(key, "vk", None)
    if isinstance(vk, int) and vk in VK_LETTERS:
        return VK_LETTERS[vk]
    if listener is not None and hasattr(listener, "canonical"):
        try:
            key = listener.canonical(key)
        except Exception:
            pass
        vk = getattr(key, "vk", None)
        if isinstance(vk, int) and vk in VK_LETTERS:
            return VK_LETTERS[vk]
    name = getattr(key, "name", None)
    if name:
        return str(name).lower()
    char = getattr(key, "char", None)
    if isinstance(char, str) and char.isprintable() and char.strip():
        return char.lower()
    text = str(key).replace("'", "").lower()
    if text.startswith("\\x") or len(text) == 1 and not text.isprintable():
        return ""
    return text


class HotkeyEngine:
    """Match configured chords with edge triggers and no stuck modifiers."""

    def __init__(
        self,
        *,
        on_pause: Callable[[], None],
        on_talk_start: Callable[[], None] | None = None,
        on_talk_end: Callable[[], None] | None = None,
        on_esc: Callable[[float], None] | None = None,
        on_private: Callable[[], None] | None = None,
        pause: str = "ctrl+alt+p",
        talk: str = "ctrl+space",
        private: str = "ctrl+alt+m",
        listener: object | None = None,
    ) -> None:
        self.on_pause = on_pause
        self.on_talk_start = on_talk_start
        self.on_talk_end = on_talk_end
        self.on_esc = on_esc
        self.on_private = on_private
        self.pause = parse_hotkey(pause)
        self.talk = parse_hotkey(talk)
        self.private = parse_hotkey(private)
        self.listener = listener
        self.current: set[str] = set()
        self.talking = False
        self.pause_held = False
        self.private_held = False

    def press(self, key: object) -> None:
        """Handle one key-down."""

        name = normalize_key(key, self.listener)
        if not name:
            return
        self.current.add(name)
        if name in {"esc", "escape"} and self.on_esc:
            self.on_esc(time.monotonic())
        if self._matches(self.pause):
            if not self.pause_held:
                self.pause_held = True
                self.on_pause()
        if self.on_private and self._matches(self.private):
            if not self.private_held:
                self.private_held = True
                self.on_private()
        if self.on_talk_start and self._matches(self.talk) and not self.talking:
            self.talking = True
            self.on_talk_start()

    def release(self, key: object) -> None:
        """Handle one key-up. Modifier release clears the pressed set."""

        name = normalize_key(key, self.listener)
        if name:
            self.current.discard(name)
        if name in MODIFIERS["ctrl"] or name in MODIFIERS["alt"] or name in MODIFIERS["shift"]:
            self.current.clear()
            self.pause_held = False
            self.private_held = False
        if not self._matches(self.pause):
            self.pause_held = False
        if not self._matches(self.private):
            self.private_held = False
        talk_key = next((part for part in self.talk if part not in MODIFIERS), "space")
        if self.talking and talk_key not in self.current:
            self.talking = False
            if self.on_talk_end:
                self.on_talk_end()

    def focus_lost(self) -> None:
        """Drop every pressed key after the foreground window changes."""

        self.current.clear()
        self.pause_held = False
        self.private_held = False
        if self.talking:
            self.talking = False
            if self.on_talk_end:
                self.on_talk_end()

    def _matches(self, chord: frozenset[str]) -> bool:
        for part in chord:
            if part in MODIFIERS:
                if not (MODIFIERS[part] & self.current):
                    return False
            elif part not in self.current:
                return False
        return bool(chord)


def configured_hotkeys() -> dict[str, str]:
    """Read hotkeys from the local config, with the documented defaults."""

    try:
        from brain.runtime import load_runtime_config

        config = load_runtime_config()
        private = getattr(config, "private_hotkey", "ctrl+alt+m")
        return {
            "pause": config.pause_hotkey or "ctrl+alt+p",
            "talk": config.push_to_talk or "ctrl+space",
            "private": private or "ctrl+alt+m",
        }
    except Exception:
        return {"pause": "ctrl+alt+p", "talk": "ctrl+space", "private": "ctrl+alt+m"}


def start_hotkeys(
    *,
    on_pause: Callable[[], None],
    on_talk_start: Callable[[], None] | None = None,
    on_talk_end: Callable[[], None] | None = None,
    on_esc: Callable[[float], None] | None = None,
    on_private: Callable[[], None] | None = None,
) -> object | None:
    """Listen for the configured pause, talk, private-mode, and Esc chords."""

    try:
        from pynput import keyboard
    except Exception:
        _write_hotkey_status(False)
        return None

    chords = configured_hotkeys()
    engine = HotkeyEngine(
        on_pause=on_pause,
        on_talk_start=on_talk_start,
        on_talk_end=on_talk_end,
        on_esc=on_esc,
        on_private=on_private,
        pause=chords["pause"],
        talk=chords["talk"],
        private=chords["private"],
    )

    def on_press(key: object) -> None:
        engine.press(key)

    def on_release(key: object) -> None:
        engine.release(key)

    try:
        listener = keyboard.Listener(on_press=on_press, on_release=on_release)
        engine.listener = listener
        listener.daemon = True
        listener.start()
    except Exception:
        _write_hotkey_status(False)
        return None
    _watch_focus(engine, listener)
    _write_hotkey_status(True)
    _write_hotkey_detail("pause,push-to-talk,private,esc")
    return listener


def probe_hotkeys(seconds: float = 0.4) -> dict[str, bool]:
    """Start the listener briefly and report whether it registered."""

    listener = start_hotkeys(on_pause=lambda: None, on_private=lambda: None)
    registered = listener is not None
    if listener is not None:
        time.sleep(max(0.0, seconds))
        stop = getattr(listener, "stop", None)
        if callable(stop):
            stop()
    return {
        "registered": registered,
        "pause": registered,
        "push_to_talk": registered,
        "private_mode": registered,
        "esc_twice": registered,
    }


def hotkey_listener_registered() -> bool:
    """Return True if the shell last recorded a live hotkey listener."""

    from brain.paths import data_dir

    path = data_dir() / "hotkeys.status"
    if not path.exists():
        return False
    return path.read_text(encoding="utf-8").strip() == "registered"


def _watch_focus(engine: HotkeyEngine, listener: object) -> None:
    if sys.platform != "win32":
        return

    def loop() -> None:
        import ctypes

        last = ctypes.windll.user32.GetForegroundWindow()
        while getattr(listener, "running", True):
            time.sleep(0.2)
            current = ctypes.windll.user32.GetForegroundWindow()
            if current != last:
                engine.focus_lost()
                last = current

    thread = threading.Thread(target=loop, daemon=True)
    thread.start()


def _write_hotkey_detail(detail: str) -> None:
    from brain.paths import data_dir

    (data_dir() / "hotkeys.detail").write_text(detail, encoding="utf-8")


def _write_hotkey_status(registered: bool) -> None:
    from brain.paths import data_dir

    path = data_dir() / "hotkeys.status"
    path.write_text("registered" if registered else "missing", encoding="utf-8")

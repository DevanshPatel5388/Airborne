"""Global hotkeys. Pause is handled in the shell process."""

from __future__ import annotations

import sys
import threading
import time
from collections.abc import Callable

VK_NAMES = {code: chr(code).lower() for code in range(0x41, 0x5B)}
VK_NAMES.update(
    {
        0x20: "space",
        0x1B: "esc",
        0x11: "ctrl",
        0xA2: "ctrl_l",
        0xA3: "ctrl_r",
        0x12: "alt",
        0xA4: "alt_l",
        0xA5: "alt_r",
        0x10: "shift",
        0xA0: "shift_l",
        0xA1: "shift_r",
    }
)
NAME_VK = {
    "space": 0x20,
    "esc": 0x1B,
    "escape": 0x1B,
    "ctrl": 0x11,
    "alt": 0x12,
    "shift": 0x10,
    "p": 0x50,
    "m": 0x4D,
}
MODIFIERS = {
    "ctrl": {"ctrl", "ctrl_l", "ctrl_r"},
    "alt": {"alt", "alt_l", "alt_r", "alt_gr"},
    "shift": {"shift", "shift_l", "shift_r"},
}
MODIFIER_VKS = {
    "ctrl": {0x11, 0xA2, 0xA3},
    "alt": {0x12, 0xA4, 0xA5},
    "shift": {0x10, 0xA0, 0xA1},
}


def parse_hotkey(spec: str) -> frozenset[str]:
    """Parse a hotkey string such as ``ctrl+alt+p``."""

    parts = [part.strip().lower() for part in spec.replace(" ", "").split("+") if part.strip()]
    aliases = {"control": "ctrl", "escape": "esc"}
    return frozenset(aliases.get(part, part) for part in parts)


def normalize_key(key: object, listener: object | None = None) -> str:
    """Identify a key by vk, then canonical form, then name, then character."""

    name = _identity(key)
    if name:
        return name
    if listener is not None and hasattr(listener, "canonical"):
        try:
            canon = listener.canonical(key)
        except Exception:
            canon = None
        if canon is not None and canon is not key:
            name = _identity(canon)
            if name:
                return name
    return ""


def _identity(key: object) -> str:
    vk = getattr(key, "vk", None)
    if isinstance(vk, int) and vk in VK_NAMES:
        return VK_NAMES[vk]
    named = getattr(key, "name", None)
    if named:
        text = str(named).lower()
        if text == "escape":
            return "esc"
        return text
    char = getattr(key, "char", None)
    if char == " ":
        return "space"
    if char == "\x1b":
        return "esc"
    if isinstance(char, str) and char.isprintable() and char.strip():
        return char.lower()
    return ""


def key_vk(key: object, listener: object | None = None) -> int | None:
    """Return the virtual-key code when Windows or the name provides one."""

    vk = getattr(key, "vk", None)
    if isinstance(vk, int):
        return vk
    name = normalize_key(key, listener)
    if name in NAME_VK:
        return NAME_VK[name]
    if len(name) == 1 and "a" <= name <= "z":
        return ord(name.upper())
    return None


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
        self.held_vks: set[int] = set()
        self.talking = False
        self.pause_held = False
        self.private_held = False

    def press(self, key: object) -> None:
        """Handle one key-down. Pause is checked before every other chord."""

        name = normalize_key(key, self.listener)
        vk = key_vk(key, self.listener)
        if vk is not None:
            self.held_vks.add(vk)
        if not name:
            return
        self.current.add(name)
        if self._matches(self.pause):
            if not self.pause_held:
                self.pause_held = True
                self.on_pause()
            return
        if self.on_private and self._matches(self.private):
            if not self.private_held:
                self.private_held = True
                self.on_private()
        if self.on_talk_start and self._matches(self.talk) and not self.talking:
            self.talking = True
            self.on_talk_start()
        if name in {"esc", "escape"} and self.on_esc:
            self.on_esc(time.monotonic())

    def release(self, key: object) -> None:
        """Handle one key-up. Modifier release clears that modifier."""

        name = normalize_key(key, self.listener)
        vk = key_vk(key, self.listener)
        if vk is not None:
            self.held_vks.discard(vk)
        if name:
            self.current.discard(name)
        if self._is_modifier(name, vk):
            self.current.clear()
            self.held_vks.clear()
            self.pause_held = False
            self.private_held = False
        if not self._matches(self.pause):
            self.pause_held = False
        if not self._matches(self.private):
            self.private_held = False
        if self.talking and not self._space_held():
            self.talking = False
            if self.on_talk_end:
                self.on_talk_end()

    def focus_lost(self) -> None:
        """Drop every pressed key after the foreground window changes."""

        self.current.clear()
        self.held_vks.clear()
        self.pause_held = False
        self.private_held = False
        if self.talking:
            self.talking = False
            if self.on_talk_end:
                self.on_talk_end()

    def _matches(self, chord: frozenset[str]) -> bool:
        for part in chord:
            if part in MODIFIERS:
                if not self._modifier_held(part):
                    return False
            elif not self._key_held(part):
                return False
        return bool(chord)

    def _modifier_held(self, part: str) -> bool:
        if MODIFIERS[part] & self.current:
            return True
        return bool(MODIFIER_VKS[part] & self.held_vks)

    def _key_held(self, part: str) -> bool:
        if part in self.current:
            return True
        vk = NAME_VK.get(part)
        if vk is not None and vk in self.held_vks:
            return True
        if len(part) == 1:
            return ord(part.upper()) in self.held_vks
        return False

    def _space_held(self) -> bool:
        return "space" in self.current or 0x20 in self.held_vks

    def _is_modifier(self, name: str, vk: int | None) -> bool:
        if name in MODIFIERS["ctrl"] or name in MODIFIERS["alt"] or name in MODIFIERS["shift"]:
            return True
        return isinstance(vk, int) and any(vk in codes for codes in MODIFIER_VKS.values())

    def _drop_modifier(self, name: str, vk: int | None) -> None:
        for part, names in MODIFIERS.items():
            if name in names or (isinstance(vk, int) and vk in MODIFIER_VKS[part]):
                self.current -= names
                self.held_vks -= MODIFIER_VKS[part]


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
    record_debug: bool = False,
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

    recorder = None
    log_path = None
    if record_debug:
        from airborne_shell.hotkey_debug import DebugRecorder, debug_log_path

        recorder = DebugRecorder()
        log_path = debug_log_path()

    def on_press(key: object) -> None:
        if recorder is not None and log_path is not None:
            line = recorder.press(key)
            with log_path.open("a", encoding="utf-8") as handle:
                handle.write(line + "\n")
        engine.press(key)

    def on_release(key: object) -> None:
        if recorder is not None and log_path is not None:
            line = recorder.release(key)
            with log_path.open("a", encoding="utf-8") as handle:
                handle.write(line + "\n")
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

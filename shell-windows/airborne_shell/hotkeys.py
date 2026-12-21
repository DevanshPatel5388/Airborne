"""Global hotkeys. Pause is handled in the shell process."""

from __future__ import annotations

import time
from collections.abc import Callable


def start_hotkeys(
    *,
    on_pause: Callable[[], None],
    on_talk_start: Callable[[], None] | None = None,
    on_talk_end: Callable[[], None] | None = None,
    on_esc: Callable[[float], None] | None = None,
    on_private: Callable[[], None] | None = None,
) -> object | None:
    """Listen for pause, push-to-talk, private mode, and Esc."""

    try:
        from pynput import keyboard
    except Exception:
        _write_hotkey_status(False)
        return None

    current: set[str] = set()
    talking = False

    def normalize(key: object) -> str:
        name = getattr(key, "name", None) or str(key).replace("'", "")
        return str(name).lower()

    def on_press(key: object) -> None:
        nonlocal talking
        name = normalize(key)
        current.add(name)
        if name in {"esc", "escape"} and on_esc:
            on_esc(time.monotonic())
        ctrl = bool({"ctrl", "ctrl_l", "ctrl_r"} & current)
        alt = bool({"alt", "alt_l", "alt_r", "alt_gr"} & current)
        if ctrl and alt and "p" in current:
            on_pause()
        if on_private and ctrl and alt and "m" in current:
            on_private()
        if on_talk_start and ctrl and "space" in current and not talking:
            talking = True
            on_talk_start()

    def on_release(key: object) -> None:
        nonlocal talking
        current.discard(normalize(key))
        if talking and "space" not in current:
            talking = False
            if on_talk_end:
                on_talk_end()

    try:
        listener = keyboard.Listener(on_press=on_press, on_release=on_release)
        listener.daemon = True
        listener.start()
    except Exception:
        _write_hotkey_status(False)
        return None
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


def _write_hotkey_detail(detail: str) -> None:
    from brain.paths import data_dir

    (data_dir() / "hotkeys.detail").write_text(detail, encoding="utf-8")


def _write_hotkey_status(registered: bool) -> None:
    from brain.paths import data_dir

    path = data_dir() / "hotkeys.status"
    path.write_text("registered" if registered else "missing", encoding="utf-8")

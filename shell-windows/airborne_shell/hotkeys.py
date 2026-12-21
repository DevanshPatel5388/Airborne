"""Global hotkeys. Pause is handled in the shell process."""

from __future__ import annotations

from collections.abc import Callable


def start_hotkeys(
    *,
    on_pause: Callable[[], None],
    on_talk_start: Callable[[], None] | None = None,
    on_talk_end: Callable[[], None] | None = None,
) -> object | None:
    """Listen for Ctrl+Alt+P and Ctrl+Space when pynput is available."""

    try:
        from pynput import keyboard
    except Exception:
        return None

    current: set[str] = set()

    def normalize(key: object) -> str:
        name = getattr(key, "name", None) or str(key).replace("'", "")
        return str(name).lower()

    def on_press(key: object) -> None:
        current.add(normalize(key))
        if {"ctrl", "ctrl_l", "ctrl_r"} & current and {"alt", "alt_l", "alt_r"} & current:
            if "p" in current:
                on_pause()
        if on_talk_start and ({"ctrl", "ctrl_l", "ctrl_r"} & current) and "space" in current:
            on_talk_start()

    def on_release(key: object) -> None:
        current.discard(normalize(key))
        if on_talk_end and "space" not in current:
            on_talk_end()

    listener = keyboard.Listener(on_press=on_press, on_release=on_release)
    listener.daemon = True
    listener.start()
    return listener

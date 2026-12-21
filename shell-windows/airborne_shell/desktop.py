"""Foreground window metadata for Windows. Safe no-ops on other systems."""

from __future__ import annotations

import sys
from dataclasses import dataclass

from brain.privacy.types import Rect, WindowInfo


@dataclass
class DesktopSnapshot:
    """What the shell knows about the current desktop."""

    window: WindowInfo
    windows: list[WindowInfo]


def snapshot() -> DesktopSnapshot:
    """Return the focused window and a short list of visible windows."""

    if sys.platform != "win32":
        window = WindowInfo(title="", app_name="", focused=True)
        return DesktopSnapshot(window=window, windows=[window])
    return _windows_snapshot()


def _windows_snapshot() -> DesktopSnapshot:
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.windll.user32
    hwnd = user32.GetForegroundWindow()
    focused = _window_info(user32, hwnd, focused=True)
    windows = [focused] if focused.title or focused.app_name else []

    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def _enum(handle: int, _lparam: int) -> bool:
        if not user32.IsWindowVisible(handle):
            return True
        info = _window_info(user32, handle, focused=handle == hwnd)
        if info.title:
            windows.append(info)
        return True

    user32.EnumWindows(_enum, 0)
    return DesktopSnapshot(window=focused, windows=windows)


def _window_info(user32: object, hwnd: int, *, focused: bool) -> WindowInfo:
    import ctypes
    from ctypes import wintypes

    length = user32.GetWindowTextLengthW(hwnd)
    buffer = ctypes.create_unicode_buffer(length + 1)
    user32.GetWindowTextW(hwnd, buffer, length + 1)
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    pid = ctypes.wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    app_name = _process_name(int(pid.value))
    return WindowInfo(
        title=buffer.value,
        app_name=app_name,
        bounds=Rect(rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top),
        focused=focused,
    )


def _process_name(pid: int) -> str:
    try:
        import ctypes
        from ctypes import wintypes

        kernel32 = ctypes.windll.kernel32
        handle = kernel32.OpenProcess(0x0410, False, pid)
        if not handle:
            return ""
        buffer = ctypes.create_unicode_buffer(260)
        size = wintypes.DWORD(260)
        kernel32.QueryFullProcessImageNameW(handle, 0, buffer, ctypes.byref(size))
        kernel32.CloseHandle(handle)
        path = buffer.value.replace("/", "\\")
        return path.rsplit("\\", 1)[-1]
    except Exception:
        return ""

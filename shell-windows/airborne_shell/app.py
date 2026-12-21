"""Windows tray entry point. Starts the overlay when PySide6 is available."""

from __future__ import annotations

import sys

from airborne_shell.runtime import ShellRuntime


def main() -> int:
    """Start the Windows shell. Default mode is dry-run."""

    mode = "dry-run"
    if "--drive" in sys.argv:
        mode = "drive"
    runtime = ShellRuntime(mode=mode, live=sys.platform == "win32")
    if sys.platform != "win32":
        print("Airborne shell dry loop. Keshav:", runtime.hover())
        print("Pause badge:", runtime.toggle_pause() or "(running)")
        return 0
    try:
        from airborne_shell.tray import run_tray
    except Exception as exc:
        print(f"Tray UI unavailable: {exc}")
        return 1
    return run_tray(runtime)


if __name__ == "__main__":
    raise SystemExit(main())

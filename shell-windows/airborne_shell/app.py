"""Windows tray entry point. Starts the overlay when PySide6 is available."""

from __future__ import annotations

import sys

from airborne_shell.runtime import ShellRuntime


def main() -> int:
    """Start the Windows shell. Default mode is dry-run."""

    mode = "dry-run"
    try:
        from brain.runtime import load_runtime_config

        mode = load_runtime_config().default_mode or "dry-run"
    except Exception:
        mode = "dry-run"
    if "--drive" in sys.argv:
        mode = "drive"
    if "--check" in sys.argv:
        return _check()
    from airborne_shell.brain_host import BrainHost

    host = BrainHost()
    host.start()
    runtime = ShellRuntime(mode=mode, live=sys.platform == "win32")
    runtime.brain_host = host
    if sys.platform != "win32" and "--ui" not in sys.argv:
        host.stop()
        print("Airborne shell dry loop. Keshav:", runtime.hover())
        print("Pause badge:", runtime.toggle_pause() or "(running)")
        return 0
    try:
        from airborne_shell.tray import run_tray
    except Exception as exc:
        print(f"Tray UI unavailable: {exc}")
        return 1
    smoke_ms = 400 if "--smoke" in sys.argv else 0
    return run_tray(runtime, smoke_ms=smoke_ms)


def _check() -> int:
    """Import the shell and brain, build a runtime, and exit without windows."""

    import brain.cli as cli
    import brain.mcp.server as mcp_server
    import brain.planner as planner
    import brain.safety.resolve_then_classify as resolver
    import brain.session as session
    import brain.skills as skills

    from airborne_shell.executor import Executor
    from airborne_shell.runtime import ShellRuntime

    loaded = (cli, mcp_server, planner, resolver, session, skills)
    if not all(loaded):
        raise RuntimeError("startup imports failed")
    ShellRuntime(mode="dry-run", live=False)
    Executor(mode="dry-run", live=False)
    try:
        import airborne_shell.tray as tray
    except ModuleNotFoundError as exc:
        missing = str(exc)
        windows_pkg = any(name in missing for name in ("PySide6", "pynput", "mss", "pywinauto"))
        if sys.platform == "win32" or not windows_pkg:
            raise
    else:
        if tray.run_tray is None:
            raise RuntimeError("tray entry missing")
    print("OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

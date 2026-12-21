"""Stop Airborne using the pid file. Never kills unrelated processes."""

from __future__ import annotations

import os
import signal
import sys
from pathlib import Path

from brain.paths import data_dir


def pid_path() -> Path:
    """Return the Airborne pid file path."""

    return data_dir() / "airborne.pid"


def read_pid() -> int | None:
    """Return the recorded Airborne pid, if the file exists."""

    path = pid_path()
    if not path.exists():
        return None
    text = path.read_text(encoding="utf-8").strip()
    return int(text) if text.isdigit() else None


def process_is_airborne(pid: int) -> bool:
    """Return True when ``pid`` looks like an Airborne Python process."""

    if pid <= 0:
        return False
    if sys.platform == "win32":
        return _windows_command(pid)
    try:
        command = Path(f"/proc/{pid}/cmdline").read_bytes().replace(b"\x00", b" ").decode()
    except OSError:
        return False
    lowered = command.lower()
    return "airborne" in lowered or "brain.cli" in lowered


def stop_airborne() -> str:
    """Stop the recorded Airborne process and remove the pid file."""

    pid = read_pid()
    if pid is None:
        return "Airborne is not running"
    if pid == os.getpid():
        _cleanup_files()
        return "stopped"
    if not process_is_airborne(pid):
        return "pid file does not belong to Airborne"
    try:
        if sys.platform == "win32":
            import subprocess

            subprocess.run(
                ["taskkill", "/PID", str(pid), "/T"],
                check=False,
                capture_output=True,
                text=True,
            )
        else:
            os.kill(pid, signal.SIGTERM)
    except OSError:
        _cleanup_files()
        return "Airborne is not running"
    _cleanup_files()
    return "stopped"


def _cleanup_files() -> None:
    for name in ("airborne.pid", "session.token", "session.port"):
        path = data_dir() / name
        if path.exists():
            path.unlink()


def _windows_command(pid: int) -> bool:
    import subprocess

    result = subprocess.run(
        [
            "powershell",
            "-NoProfile",
            "-Command",
            f"(Get-CimInstance Win32_Process -Filter \"ProcessId={pid}\").CommandLine",
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    text = (result.stdout or "").lower()
    return "airborne" in text or "airborne_shell" in text

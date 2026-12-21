"""Headless start of the window, overlay flags, and a clean stop."""

import os

from brain.shutdown import read_pid

from airborne_shell.brain_host import BrainHost
from airborne_shell.loop import run_loop
from airborne_shell.runtime import ShellRuntime


def test_loop_stops_when_runtime_stops(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    host = BrainHost()
    host.start()
    runtime = ShellRuntime()
    runtime.brain_host = host
    runtime.running = False
    try:
        run_loop(runtime)
    finally:
        host.stop()
    assert runtime.running is False


def test_smoke_window_and_shutdown(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    try:
        from PySide6.QtWidgets import QApplication
    except ImportError:
        return
    from airborne_shell.tray import run_tray

    host = BrainHost()
    host.start()
    runtime = ShellRuntime(live=False)
    runtime.brain_host = host
    app = QApplication.instance() or QApplication([])
    code = run_tray(runtime, smoke_ms=200)
    assert code == 0
    assert runtime.running is False
    assert read_pid() is None
    assert not host.alive()
    del app

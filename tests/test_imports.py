"""Fresh-process imports must not crash on the planner/safety cycle."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
MODULES = (
    "brain.cli",
    "brain.session",
    "brain.skills",
    "brain.mcp.server",
    "brain.safety.resolve_then_classify",
    "brain.planner",
    "airborne_shell.app",
    "airborne_shell.executor",
    "airborne_shell.runtime",
    "airborne_shell.tray",
)
WINDOWS_PACKAGES = ("PySide6", "pynput", "mss", "pywinauto", "sounddevice")


def _env() -> dict[str, str]:
    env = os.environ.copy()
    extra = os.pathsep.join([str(ROOT), str(ROOT / "shell-windows")])
    env["PYTHONPATH"] = extra + os.pathsep + env.get("PYTHONPATH", "")
    return env


def _run(code: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-c", code],
        cwd=ROOT,
        env=_env(),
        capture_output=True,
        text=True,
        check=False,
    )


@pytest.mark.parametrize("module", MODULES)
def test_module_imports_in_a_fresh_process(module: str) -> None:
    result = _run(f"import {module}")
    if result.returncode == 0:
        return
    err = result.stderr
    windows_missing = any(name in err for name in WINDOWS_PACKAGES)
    if sys.platform != "win32" and "ModuleNotFoundError" in err and windows_missing:
        pytest.skip(f"{module} needs a Windows-only package")
    raise AssertionError(err or result.stdout)


def test_shell_check_flag_prints_ok() -> None:
    result = subprocess.run(
        [sys.executable, "-m", "airborne_shell.app", "--check"],
        cwd=ROOT,
        env=_env(),
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    assert "OK" in result.stdout


def test_resolve_then_classify_does_not_import_planner() -> None:
    text = (ROOT / "brain" / "safety" / "resolve_then_classify.py").read_text(encoding="utf-8")
    assert "brain.planner" not in text

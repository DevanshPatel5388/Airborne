"""Close-out tests for confirm, executor gate, shared pause, and secrets."""

from pathlib import Path

from brain.pause import PauseSwitch
from brain.providers.mock import MockProvider
from brain.safety.gate import classify
from brain.session import Session

from airborne_shell.runtime import ShellRuntime


def test_typed_password_like_text_is_blocked() -> None:
    assert classify('type "hunter2"').verdict == "block"
    assert classify('type "hello there"').verdict == "safe"


def test_executor_refuses_ungated_confirm_and_block() -> None:
    runtime = ShellRuntime()
    assert runtime.act('type "hunter2"') == "block"
    assert runtime.act("click Send") == "confirm"
    assert runtime.pending_confirm == "click Send"
    assert runtime.approve() == "preview"


def test_cli_pause_file_stops_a_session(tmp_path: Path) -> None:
    pause = PauseSwitch()
    pause.pause()
    session = Session(MockProvider(), pause=PauseSwitch())
    assert session.run("scroll down") == []
    pause.resume()
    commands = session.run("scroll down")
    assert commands


def test_session_token_file_is_owner_only(tmp_path: Path) -> None:
    from brain.cli import _write_secret

    path = tmp_path / "session.token"
    _write_secret(path, "abc")
    assert path.read_text(encoding="utf-8") == "abc"
    import sys

    if sys.platform == "win32":
        import os
        import subprocess

        user = os.environ.get("USERNAME") or ""
        listing = subprocess.check_output(["icacls", str(path)], text=True)
        assert user.lower() in listing.lower()
        assert "(I)" not in listing
    else:
        assert oct(path.stat().st_mode & 0o777) == "0o600"

"""Reliability helpers: friendly errors, log rotation, and brain restart."""

from brain.friendly import friendly_error
from brain.log_rotate import rotate_if_needed

from airborne_shell.brain_host import BrainHost


def test_friendly_errors_have_one_fix() -> None:
    for kind in ("quota", "invalid_key", "offline", "tesseract", "hotkey"):
        message, fix = friendly_error(kind)
        assert message
        assert fix


def test_log_rotation_trims_large_file(tmp_path) -> None:
    path = tmp_path / "what-was-sent.jsonl"
    path.write_text(
        "\n".join(f"line {index}" for index in range(5000)) + "\n",
        encoding="utf-8",
    )
    rotate_if_needed(path, now=path.stat().st_mtime + 25 * 3600)
    assert len(path.read_text(encoding="utf-8").splitlines()) <= 200


def test_brain_restarts_after_stop(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    host = BrainHost()
    host.start()
    assert host.server is not None
    host.server.stop()
    assert host.restart_if_dead()
    try:
        assert host.alive()
    finally:
        host.stop()

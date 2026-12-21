"""Headless start and stop of the local brain host."""

from brain.shutdown import read_pid, stop_airborne

from airborne_shell.brain_host import BrainHost


def test_start_and_stop_clears_pid(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    host = BrainHost()
    host.start()
    assert host.alive()
    assert read_pid() is not None
    host.stop()
    assert not host.alive()
    assert read_pid() is None


def test_stop_ignores_foreign_pid(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    (tmp_path / "airborne.pid").write_text("1", encoding="utf-8")
    message = stop_airborne()
    assert "does not belong" in message or message == "Airborne is not running"

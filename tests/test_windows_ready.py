"""Free speech, live hotkeys, Keshav polish, packaging, and doctor perf."""

from pathlib import Path

from brain.cli import main
from brain.speech import speak, transcribe_os

from airborne_shell.companion import CompanionMotion, ease
from airborne_shell.hotkeys import probe_hotkeys
from airborne_shell.keshav import COLOURS, describe


def test_speech_defaults_to_os_and_cloud_stays_off() -> None:
    assert speak("hello", cloud=False) == "hello"
    assert transcribe_os(b"", cloud=True) == ""
    assert transcribe_os(b"wav", cloud=False) == ""


def test_doctor_live_and_perf(capsys, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_KEYSTORE", "memory")
    monkeypatch.setattr("brain.cli._sample_perf", lambda _seconds: (0.4, 80.0))
    monkeypatch.setattr("brain.cli._live_hotkeys", lambda: True)
    assert main(["doctor", "--live", "--perf"]) == 0
    output = capsys.readouterr().out
    assert "hotkey listener registered: yes" in output
    assert "hotkeys: pause, push-to-talk, private mode, Esc-twice" in output
    assert "idle cpu:" in output
    assert "ram:" in output


def test_hotkey_probe_reports_registration(monkeypatch) -> None:
    monkeypatch.setattr(
        "airborne_shell.hotkeys.start_hotkeys",
        lambda **_kwargs: None,
    )
    result = probe_hotkeys(0.0)
    assert result["registered"] is False
    assert result["pause"] is False


def test_keshav_motion_bubble_and_colours() -> None:
    motion = CompanionMotion()
    motion.state = "paused"
    motion.say("Keshav is paused")
    x, y = motion.step(100, 80)
    assert x > 40 and y > 40
    assert motion.label() == "Keshav is paused"
    assert motion.colour() == COLOURS["paused"]
    assert COLOURS["error"] != COLOURS["idle"]
    assert describe("quota") == "Free quota used up for now"
    assert ease(0, 10) > 0
    motion.click()
    assert motion.ripple == 12


def test_build_script_documents_smartscreen() -> None:
    text = Path("scripts/build.ps1").read_text(encoding="utf-8")
    assert "pyinstaller==6.11.1" in text
    assert "SmartScreen" in text
    assert "StartMenu" in text

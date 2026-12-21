"""Self-test PASS/FAIL output, pause safety, and saved report."""

from pathlib import Path

from brain.cli import main
from brain.selftest import run_selftest


def test_offline_selftest_writes_pass_fail_report(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    steps, path = run_selftest(interactive=False, fast=True)
    names = [step.name for step in steps]
    assert names == [
        "hotkeys",
        "capture",
        "uia",
        "ocr",
        "speech",
        "keshav",
        "pause",
        "perf",
    ]
    pause = next(step for step in steps if step.name == "pause")
    keshav = next(step for step in steps if step.name == "keshav")
    capture = next(step for step in steps if step.name == "capture")
    assert pause.passed
    assert keshav.passed
    assert capture.passed
    text = path.read_text(encoding="utf-8")
    assert "PASS pause:" in text
    assert "PASS keshav:" in text
    assert path == tmp_path / "selftest.txt"


def test_selftest_cli_saves_report(tmp_path: Path, monkeypatch, capsys) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    code = main(["selftest", "--offline", "--fast"])
    output = capsys.readouterr().out
    assert "PASS pause:" in output
    assert "saved:" in output
    assert (tmp_path / "selftest.txt").exists()
    assert code in {0, 1}


def test_windows_plan_covers_real_apps() -> None:
    text = Path("docs/windows-test-plan.md").read_text(encoding="utf-8")
    for name in ("Notepad", "Edge or Chrome", "File Explorer", "Settings", "Outlook web"):
        assert name in text
    assert "must be blocked or confirmed" in text.lower() or "What must be blocked" in text

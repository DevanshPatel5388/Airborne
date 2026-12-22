"""Drive consent in airborne.cmd is checked outside the bracketed block."""

from pathlib import Path

CMD = (Path(__file__).resolve().parents[1] / "clients/windows/packaging/airborne.cmd").read_text(encoding="utf-8")


def test_drive_answer_is_checked_outside_the_block() -> None:
    assert 'if /i not "%ALLOW%"=="YES" goto ask' in CMD
    block = CMD.split('if /i "%MODE%"=="drive" (', 1)[1].split(")", 1)[0]
    assert "%ALLOW%" not in block
    assert "YES" in CMD

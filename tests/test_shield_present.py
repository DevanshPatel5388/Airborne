"""The privacy layer is wired in, on both sides. In December 2026 one commit
replaced the whole tree and took the earlier privacy code with it; this fails
when that happens again."""

import tomllib
from pathlib import Path

ROOT = Path(__file__).parents[1]

WIRED = {
    "src/airborne/providers/__init__.py": ["calls.shield_provider(", "free.check("],
    "src/airborne/decide/__init__.py": ["calls.shield_decider(", "free.check("],
    "src/airborne/live/__init__.py": ["calls.shield_live(", "free.check("],
    "src/airborne/audio/stt.py": ["free.check("],
    "src/airborne/cli.py": ["return harden(cfg)"],
    "src/airborne/telemetry.py": ["hide_all(fields)"],
    "src/airborne/tasks/__init__.py": ["hide(title)", "hide(text)"],
    "src/airborne/brain/loop.py": ["task_problem(task)", "types_placeholder(cmd.raw)"],
    "src/airborne/server/session.py": ["task_problem(text)", "require_masked(self.cfg)"],
    "clients/windows/src/win/capture.rs": ["self.mask.apply(&mut img, plan.region, None", "Some(target), &before"],
    "clients/core/src/session.rs": ["NOT_MASKED", "goes_to_protected("],
    "clients/core/src/hide.rs": ["src/airborne/shield/rules.json", "src/airborne/shield/cases.json"],
}


def test_every_piece_is_wired():
    for name, needles in WIRED.items():
        text = (ROOT / name).read_text(encoding="utf-8")
        for needle in needles:
            assert needle in text, f"{name} no longer has {needle}"


def test_windows_masks_before_it_encodes():
    text = (ROOT / "clients/windows/src/win/capture.rs").read_text(encoding="utf-8")
    grab = text[text.index("fn grab(") :]
    assert grab.count("self.encode(") == grab.count("self.mask.apply(") == 2
    for part in grab.split("self.encode(")[:-1]:
        assert "self.mask.apply(" in part


def test_the_rules_ship_with_the_brain():
    data = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))
    assert "shield/rules.json" in data["tool"]["setuptools"]["package-data"]["airborne"]


def test_the_start_script_makes_a_brain_only_this_window_can_use():
    text = (ROOT / "scripts/windows-start.ps1").read_text(encoding="utf-8")
    assert "AIRBORNE_OWNER_TOKEN" in text and "AIRBORNE_OWNER_BRAIN" in text
    assert "fake:demo" not in text


def test_drive_needs_a_fresh_yes_every_time():
    """cmd expands %ALLOW% when it reads a bracketed block, so a check inside
    the block sees the answer to the previous question."""
    text = (ROOT / "clients/windows/packaging/airborne.cmd").read_text(encoding="utf-8")
    start = text.index('if /i "%MODE%"=="drive" (')
    block = text[start : text.index("\n)", start)]
    assert 'set "ALLOW="' in block and "%ALLOW%" not in block
    after = text[start + len(block) :]
    assert after.index('if /i not "%ALLOW%"=="YES" goto ask') < after.index("--allow-drive")

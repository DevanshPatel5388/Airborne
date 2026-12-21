"""Headless view-model tests for the main window."""

import os

from airborne_shell.task import PlanStep
from airborne_shell.viewmodel import plan_rows, protected_banner, state_pill, usage_bars


def test_state_pill_matches_keshav_colour() -> None:
    label, colour = state_pill("listening")
    assert label == "Listening"
    assert colour == "#38BDF8"
    assert state_pill("paused")[0] == "Paused"


def test_plan_rows_badges_and_plain_words() -> None:
    rows = plan_rows(
        [
            PlanStep('click 10 20 "Save"', "safe", "done"),
            PlanStep('click "Pay now"', "confirm", "waiting", "needs approval"),
            PlanStep("shell dir", "block", "blocked", "blocked by safety gate"),
        ]
    )
    assert rows[0].text == "Click Save"
    assert rows[0].badge == "Safe"
    assert rows[1].badge == "Needs approval"
    assert rows[2].badge == "Blocked"


def test_usage_bars_use_ninety_percent_cap() -> None:
    bars = usage_bars({"gemini": (10, 500)}, {"gemini": (3, 12)})
    assert bars[0].minute_cap == 9
    assert bars[0].day_cap == 450
    assert bars[0].minute_used == 3


def test_protected_banner_for_banking_title() -> None:
    text = protected_banner("Online Banking", "chrome")
    assert text.startswith("Protected:")
    assert protected_banner("Untitled - Notepad", "notepad") == ""


def test_window_builds_offscreen() -> None:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    try:
        from PySide6.QtWidgets import QApplication
    except ImportError:
        return
    from airborne_shell.controller import ShellController
    from airborne_shell.runtime import ShellRuntime
    from airborne_shell.window import build_window

    app = QApplication.instance() or QApplication([])
    window = build_window(ShellController(ShellRuntime()))
    window.refresh()
    assert window.pill.text() == "Idle"
    assert window.windowTitle() == "Airborne"
    from PySide6.QtWidgets import QLabel

    from airborne_shell.runtime import ShellRuntime

    live = ShellRuntime()
    live.last_window_title = "Online Banking"
    bank = build_window(ShellController(live))
    bank.show()
    bank.refresh()
    banner = bank.findChild(QLabel, "protectedBanner")
    assert banner is not None
    assert banner.isVisible()
    assert "Protected:" in banner.text()
    bank.close()
    window.close()
    del app

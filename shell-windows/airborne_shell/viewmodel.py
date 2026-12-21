"""Headless view-model for the Airborne main window."""

from __future__ import annotations

from dataclasses import dataclass

from airborne_shell.keshav import COLOURS
from airborne_shell.task import PlanStep, plain_words

PILL_LABELS = {
    "idle": "Idle",
    "listening": "Listening",
    "thinking": "Thinking",
    "working": "Working",
    "paused": "Paused",
    "quota": "Quota",
    "error": "Error",
    "done": "Done",
}

BADGES = {
    "safe": "Safe",
    "confirm": "Needs approval",
    "block": "Blocked",
}


@dataclass
class PlanRow:
    """One row in the live plan panel."""

    status: str
    text: str
    badge: str
    command: str
    reason: str = ""


@dataclass
class UsageBar:
    """One free-provider usage bar against the 90% self-cap."""

    provider: str
    minute_used: int
    minute_cap: int
    day_used: int
    day_cap: int


def state_pill(state: str) -> tuple[str, str]:
    """Return the pill label and Keshav colour for ``state``."""

    key = state if state in PILL_LABELS else "idle"
    return PILL_LABELS[key], COLOURS[key]


def plan_rows(steps: list[PlanStep]) -> list[PlanRow]:
    """Build plan rows with plain words and gate badges."""

    rows = []
    for step in steps:
        rows.append(
            PlanRow(
                status=step.status,
                text=plain_words(step.command),
                badge=BADGES.get(step.verdict, "Safe"),
                command=step.command,
                reason=step.reason,
            )
        )
    return rows


def usage_bars(
    limits: dict[str, tuple[int, int]],
    used: dict[str, tuple[int, int]],
    *,
    cap_ratio: float = 0.9,
) -> list[UsageBar]:
    """Return usage bars capped at 90% of each free-provider limit."""

    bars = []
    for name, (rpm, rpd) in limits.items():
        minute_used, day_used = used.get(name, (0, 0))
        bars.append(
            UsageBar(
                provider=name,
                minute_used=minute_used,
                minute_cap=max(1, int(rpm * cap_ratio)),
                day_used=day_used,
                day_cap=max(1, int(rpd * cap_ratio)),
            )
        )
    return bars


def protected_banner(window_title: str, app_name: str = "", url: str = "") -> str:
    """Return the protected banner text, or empty when the window is ordinary."""

    from brain.privacy.blocklist import load_blocklist, matches_blocklist

    if matches_blocklist(
        load_blocklist(),
        window_title=window_title,
        app_name=app_name,
        url=url,
    ):
        return "Protected: Airborne is paused for this window"
    return ""

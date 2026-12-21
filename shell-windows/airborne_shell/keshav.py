"""Keshav companion state names and colours."""

from __future__ import annotations

STATES = ("idle", "listening", "thinking", "working", "paused", "error", "done")

COLOURS = {
    "idle": "#2563EB",
    "listening": "#38BDF8",
    "thinking": "#1E40AF",
    "working": "#38BDF8",
    "paused": "#64748B",
    "error": "#D97706",
    "done": "#2563EB",
}


def describe(state: str) -> str:
    """Return a short hover label for Keshav."""

    if state not in STATES:
        state = "idle"
    if state == "paused":
        return "Keshav is paused"
    if state == "working":
        return "Keshav is on it"
    return f"Keshav is {state}"

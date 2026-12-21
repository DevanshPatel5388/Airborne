"""Keshav companion state names and colours."""

from __future__ import annotations

COLOURS = {
    "idle": "#2563EB",
    "listening": "#38BDF8",
    "thinking": "#1E40AF",
    "working": "#38BDF8",
    "paused": "#1D4ED8",
    "quota": "#1E3A8A",
    "error": "#D97706",
    "done": "#2563EB",
}


STATES = ("idle", "listening", "thinking", "working", "paused", "quota", "error", "done")


def describe(state: str) -> str:
    """Return a short hover label for Keshav."""

    if state not in STATES:
        state = "idle"
    if state == "paused":
        return "Keshav is paused"
    if state == "quota":
        return "Free quota used up for now"
    if state == "working":
        return "Keshav is on it"
    return f"Keshav is {state}"

"""Command-line grammar shared by the planner, instant commands, and executor."""

from __future__ import annotations

import re
from dataclasses import dataclass

VERBS = frozenset(
    {
        "move",
        "click",
        "double",
        "right",
        "drag",
        "scroll",
        "type",
        "press",
        "hold",
        "release",
        "wait",
        "open",
        "say",
        "done",
        "point",
        "task",
        "note",
        "close",
        "switch",
        "find",
        "shot",
        "speak",
    }
)

LINE_RE = re.compile(
    r"^(?P<verb>[a-z]+)(?:\s+(?P<rest>.*))?$",
    re.I,
)


@dataclass(frozen=True)
class Command:
    """One parsed command line."""

    verb: str
    rest: str
    raw: str


def parse_line(line: str) -> Command | None:
    """Parse one command line. Return None if the verb is unknown."""

    text = line.strip()
    if not text:
        return None
    match = LINE_RE.match(text)
    if not match:
        return None
    verb = match.group("verb").lower()
    if verb not in VERBS:
        return None
    return Command(verb=verb, rest=(match.group("rest") or "").strip(), raw=text)


def is_command_line(line: str) -> bool:
    """Return True if ``line`` is a known command."""

    return parse_line(line) is not None

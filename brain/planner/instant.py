"""Local instant-command grammar. No model call."""

from __future__ import annotations

import re

INSTANT_PATTERNS: tuple[tuple[re.Pattern[str], str], ...] = (
    (re.compile(r"^scroll down(?: (\d+))?$", re.I), "scroll"),
    (re.compile(r"^scroll up(?: (\d+))?$", re.I), "scroll"),
    (re.compile(r"^go back$", re.I), "back"),
    (re.compile(r"^press (.+)$", re.I), "press"),
    (re.compile(r"^open (.+)$", re.I), "open"),
    (re.compile(r"^click$", re.I), "click"),
    (re.compile(r"^type (.+)$", re.I), "type"),
)


def parse_instant(text: str) -> list[str] | None:
    """Return command lines if ``text`` is an instant command, else None."""

    request = " ".join(text.strip().split())
    if not request:
        return None
    lowered = request.lower()
    if lowered.startswith("scroll down"):
        amount = _amount(lowered, default=3)
        return [f"scroll 0 0 0 {amount}"]
    if lowered.startswith("scroll up"):
        amount = _amount(lowered, default=3)
        return [f"scroll 0 0 0 {-amount}"]
    if lowered in {"go back", "back"}:
        return ["press alt+left"]
    if lowered in {"next tab", "next"}:
        return ["press ctrl+tab"]
    if lowered in {"previous tab", "prev tab"}:
        return ["press ctrl+shift+tab"]
    if lowered in {"zoom in"}:
        return ["press ctrl+="]
    if lowered in {"zoom out"}:
        return ["press ctrl+-"]
    if lowered.startswith("press "):
        keys = request[6:].strip().replace(" ", "")
        return [f"press {keys}"]
    if lowered.startswith("open "):
        target = request[5:].strip().strip('"')
        return [f'open "{target}"']
    if lowered == "click":
        return ["click"]
    if lowered.startswith("type "):
        typed = request[5:].strip().strip('"')
        return [f'type "{typed}"']
    return None


def _amount(text: str, default: int) -> int:
    match = re.search(r"(\d+)", text)
    if match:
        return max(1, int(match.group(1)))
    if "a bit" in text or "a little" in text:
        return 1
    return default

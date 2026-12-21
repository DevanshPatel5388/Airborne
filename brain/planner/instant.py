"""Local instant-command grammar. No model call."""

from __future__ import annotations

import re

_LAST_SCROLL = "scroll 0 0 0 3"


def parse_instant(text: str) -> list[str] | None:
    """Return command lines if ``text`` is an instant command, else None."""

    request = " ".join(text.strip().rstrip(".").split())
    if not request:
        return None
    lowered = request.lower()
    compound = re.match(r"open (.+?) and type (.+)$", request, re.I)
    if compound:
        app = compound.group(1).strip().strip('"')
        typed = compound.group(2).strip().strip('"')
        return [f'open "{app}"', f'type "{typed}"']
    if lowered.startswith("scroll down"):
        return [_scroll(_amount(lowered, default=3))]
    if lowered.startswith("scroll up"):
        return [_scroll(-_amount(lowered, default=3))]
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
    if lowered in {"again", "a little more", "a bit more"}:
        return [_LAST_SCROLL if lowered == "again" else "scroll 0 0 0 1"]
    if lowered in {"click", "left click"}:
        return ["click"]
    if lowered in {"double click", "double-click"}:
        return ["double"]
    if lowered in {"right click", "right-click"}:
        return ["right"]
    if lowered.startswith("press "):
        keys = request[6:].strip().replace(" ", "")
        return [f"press {keys}"]
    expanded = _expanded(request, lowered)
    if expanded is not None:
        return expanded
    if lowered.startswith("open "):
        target = request[5:].strip().strip('"')
        return [f'open "{target}"']
    if lowered.startswith("type "):
        typed = request[5:].strip().strip('"')
        return [f'type "{typed}"']
    if lowered.startswith("wait "):
        amount = _amount(lowered, default=500)
        millis = amount if amount >= 50 else amount * 1000
        return [f"wait {millis}"]
    if lowered in {"stop", "cancel"}:
        return ['say "Stopped"']
    return None


def _expanded(request: str, lowered: str) -> list[str] | None:
    shortcuts = {
        "new tab": ['press ctrl+t'],
        "close tab": ["press ctrl+w"],
        "copy": ["press ctrl+c"],
        "paste": ["press ctrl+v"],
        "undo": ["press ctrl+z"],
        "maximize": ["press win+up"],
        "minimize": ["press win+down"],
        "snap left": ["press win+left"],
        "snap right": ["press win+right"],
        "volume up": ["press volumeup"],
        "volume down": ["press volumedown"],
        "mute": ["press volumemute"],
        "screenshot": ['shot "screen.jpg"'],
        "screenshot to file": ['shot "screen.jpg"'],
        "read selected text": ["speak selection"],
        "read selected text aloud": ["speak selection"],
    }
    if lowered in shortcuts:
        return shortcuts[lowered]
    if lowered.startswith("close "):
        return [f'close "{request[6:].strip().strip(chr(34))}"']
    if lowered.startswith("switch to ") or lowered.startswith("switch "):
        target = request.split(" ", 2)[-1] if lowered.startswith("switch to ") else request[7:]
        return [f'switch "{target.strip().strip(chr(34))}"']
    if lowered.startswith("go to "):
        return [f'open "{request[6:].strip().strip(chr(34))}"']
    if lowered.startswith("search for "):
        query = request[11:].strip().strip('"')
        return ["press ctrl+l", f'type "{query}"', "press enter"]
    if lowered.startswith("find "):
        return [f'find "{request[5:].strip().strip(chr(34))}"']
    return None


def remember_scroll(line: str) -> None:
    """Remember the last scroll line for ``again``."""

    global _LAST_SCROLL
    if line.startswith("scroll"):
        _LAST_SCROLL = line


def _scroll(dy: int) -> str:
    line = f"scroll 0 0 0 {dy}"
    remember_scroll(line)
    return line


def _amount(text: str, default: int) -> int:
    match = re.search(r"(\d+)", text)
    if match:
        return max(1, int(match.group(1)))
    if "a bit" in text or "a little" in text:
        return 1
    return default

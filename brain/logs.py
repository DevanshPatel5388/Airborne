"""Search local replay and What-was-sent logs."""

from __future__ import annotations

from brain.audit import AuditLog
from brain.replay.log import replay


def search_logs(query: str) -> list[str]:
    """Return replay and sent-log lines that contain ``query``."""

    needle = query.strip().lower()
    lines = replay().splitlines()
    for row in AuditLog().read():
        lines.append(f"{row.get('kind')} {row.get('payload')}")
    if not needle:
        return lines
    return [line for line in lines if needle in line.lower()]

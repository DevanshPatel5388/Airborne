"""Compact accessibility element lists and local ID targeting.

This module stays free of planner imports so the safety gate can resolve
``element:N`` without loading the streaming planner.
"""

from __future__ import annotations

import re

from brain.privacy.fields import accessibility_dump
from brain.privacy.types import AccessibleNode, Rect

ELEMENT_RE = re.compile(r"\belement:(\d+)\b", re.I)


def element_list(nodes: list[AccessibleNode]) -> str:
    """Return the compact element list sent to the planner."""

    return accessibility_dump(nodes)


def tree_is_enough(nodes: list[AccessibleNode], request: str = "") -> bool:
    """Return True when the accessibility tree can plan without a screenshot."""

    named = [node for node in nodes if node.name.strip() and node.enabled]
    if not named:
        return False
    lowered = request.lower()
    matches = [node for node in named if node.name.lower() in lowered]
    if len(matches) > 1 and len({node.name.lower() for node in matches}) < len(matches):
        return False
    return True


def wants_screenshot(text: str) -> bool:
    """Return True if the planner asked for a screenshot."""

    lowered = text.lower()
    return "need screenshot" in lowered or "send screenshot" in lowered


def resolve_element(command: str, nodes: list[AccessibleNode]) -> str:
    """Replace ``element:N`` with the element centre when the ID exists."""

    match = ELEMENT_RE.search(command)
    if not match:
        return command
    wanted = int(match.group(1))
    for index, node in enumerate(nodes, start=1):
        element_id = node.element_id or index
        if element_id != wanted:
            continue
        if node.bounds is None:
            return command
        x, y = _centre(node.bounds)
        verb = command.split()[0]
        label = f' "{node.name}"' if node.name else ""
        return f"{verb} {x} {y}{label}"
    return command


def _centre(bounds: Rect) -> tuple[int, int]:
    return bounds.x + max(0, bounds.w // 2), bounds.y + max(0, bounds.h // 2)

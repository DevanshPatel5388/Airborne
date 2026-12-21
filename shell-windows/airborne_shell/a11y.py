"""Windows UI Automation snapshot. Password values are never returned."""

from __future__ import annotations

import sys

from brain.privacy.fields import is_secure_field
from brain.privacy.types import AccessibleNode, Rect


def snapshot(limit: int = 80) -> list[AccessibleNode]:
    """Return accessibility nodes for the focused window."""

    if sys.platform != "win32":
        return []
    try:
        return _uia_snapshot(limit)
    except Exception:
        return []


def snapshot_named(names: tuple[str, ...], limit: int = 80) -> tuple[str, list[AccessibleNode]]:
    """Read a Notepad or browser tree by process name, without requiring focus."""

    if sys.platform != "win32":
        return "", []
    try:
        from pywinauto import Desktop

        desktop = Desktop(backend="uia")
        for window in desktop.windows():
            title = str(window.window_text() or "")
            process = _process_label(window)
            label = f"{title} {process}".lower()
            if any(name in label for name in names):
                return title or process, _nodes_from_window(window, limit)
    except Exception:
        return "", []
    return "", []


def _process_label(window: object) -> str:
    try:
        from airborne_shell.desktop import _process_name

        pid = int(getattr(window.element_info, "process_id", 0) or 0)
        return _process_name(pid)
    except Exception:
        return ""


def _uia_snapshot(limit: int) -> list[AccessibleNode]:
    from pywinauto import Desktop

    desktop = Desktop(backend="uia")
    window = desktop.window(active_only=True)
    return _nodes_from_window(window, limit)


def _nodes_from_window(window: object, limit: int) -> list[AccessibleNode]:
    nodes: list[AccessibleNode] = []
    for element in window.descendants():
        if len(nodes) >= limit:
            break
        info = element.element_info
        role = str(getattr(info, "control_type", "") or "")
        name = str(getattr(info, "name", "") or "")
        is_password = bool(getattr(info, "is_password", False)) or role.lower() == "edit" and (
            "password" in name.lower()
        )
        value = ""
        if not is_password:
            try:
                value = str(element.window_text() or "")
            except Exception:
                value = ""
        bounds = None
        try:
            rect = element.rectangle()
            bounds = Rect(rect.left, rect.top, rect.width(), rect.height())
        except Exception:
            bounds = None
        enabled = bool(getattr(info, "enabled", True))
        focused = bool(getattr(info, "has_keyboard_focus", False))
        node = AccessibleNode(
            role=role or "unknown",
            name=name,
            value="" if is_password else value,
            bounds=bounds,
            is_password=is_password,
            enabled=enabled,
            focused=focused,
            element_id=len(nodes) + 1,
        )
        if is_secure_field(node):
            node = AccessibleNode(
                role=node.role,
                name=node.name,
                value="",
                bounds=node.bounds,
                is_password=True,
                enabled=node.enabled,
                focused=node.focused,
                element_id=node.element_id,
            )
        nodes.append(node)
    return nodes

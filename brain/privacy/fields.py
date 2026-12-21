"""Detect and blank password / secure text fields."""

from __future__ import annotations

from brain.privacy.types import AccessibleNode, Rect

PASSWORD_ROLES = frozenset(
    {
        "password",
        "securetextfield",
        "axsecuretextfield",
        "editpassword",
    }
)


def is_secure_field(node: AccessibleNode) -> bool:
    """Return True if the node is a password or secure text field.

    Matches UI Automation ``IsPassword``, macOS ``AXSecureTextField``, and
    generic password roles.
    """

    if node.is_password:
        return True
    role = node.role.replace(" ", "").replace("_", "").lower()
    return role in PASSWORD_ROLES


def secure_field_bounds(nodes: list[AccessibleNode]) -> list[Rect]:
    """Return bounds of every secure field that has a rectangle."""

    bounds: list[Rect] = []
    for node in nodes:
        if is_secure_field(node) and node.bounds is not None:
            bounds.append(node.bounds)
    return bounds


def blank_secure_values(nodes: list[AccessibleNode]) -> list[AccessibleNode]:
    """Return copies of ``nodes`` with password values stripped."""

    cleaned: list[AccessibleNode] = []
    for node in nodes:
        if is_secure_field(node):
            cleaned.append(
                AccessibleNode(
                    role=node.role,
                    name=node.name,
                    value="",
                    bounds=node.bounds,
                    is_password=True,
                    enabled=node.enabled,
                    focused=node.focused,
                    element_id=node.element_id,
                )
            )
        else:
            cleaned.append(node)
    return cleaned


def accessibility_dump(nodes: list[AccessibleNode]) -> str:
    """Serialize nodes to a compact element list, omitting secure-field values."""

    lines: list[str] = []
    for index, node in enumerate(blank_secure_values(nodes), start=1):
        element_id = node.element_id or index
        bounds = ""
        if node.bounds is not None:
            bounds = f"{node.bounds.x},{node.bounds.y},{node.bounds.w},{node.bounds.h}"
        value = "" if node.is_password else node.value
        lines.append(
            " ".join(
                part
                for part in (
                    f"element:{element_id}",
                    f"role={node.role}",
                    f"name={node.name}",
                    f"bounds={bounds}" if bounds else "",
                    f"enabled={str(node.enabled).lower()}",
                    f"focused={str(node.focused).lower()}",
                    f"value={value}" if value else "",
                )
                if part
            )
        )
    return "\n".join(lines)

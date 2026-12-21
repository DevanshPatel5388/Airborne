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
                )
            )
        else:
            cleaned.append(node)
    return cleaned


def accessibility_dump(nodes: list[AccessibleNode]) -> str:
    """Serialize nodes to text, omitting secure-field values."""

    lines: list[str] = []
    for node in blank_secure_values(nodes):
        value = "" if node.is_password else node.value
        lines.append(f"{node.role}\t{node.name}\t{value}".rstrip())
    return "\n".join(lines)

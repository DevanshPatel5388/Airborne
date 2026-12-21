"""Redact secrets from accessibility text, clipboard, notes, and tool output."""

from __future__ import annotations

from brain.privacy.patterns import REDACTED, find_sensitive_spans


def redact_text(
    text: str,
    *,
    redact_contact_info: bool | None = None,
) -> tuple[str, list[str]]:
    """Replace sensitive spans in ``text`` with a placeholder.

    Args:
        text: Untrusted text that may contain secrets.
        redact_contact_info: Optional override for email and phone redaction.

    Returns:
        A pair of (redacted text, finding kinds). Finding kinds never include
        the secret values themselves.
    """

    if not text:
        return text, []
    spans = find_sensitive_spans(text, redact_contact_info=redact_contact_info)
    if not spans:
        return text, []
    pieces: list[str] = []
    cursor = 0
    kinds: list[str] = []
    for start, end, kind in spans:
        pieces.append(text[cursor:start])
        pieces.append(REDACTED)
        kinds.append(kind)
        cursor = end
    pieces.append(text[cursor:])
    return "".join(pieces), kinds


def redact_clipboard_for_paste(clipboard_text: str) -> tuple[str, list[str]]:
    """Redact clipboard contents before a paste command.

    Airborne does not read the clipboard unless the user issues a paste
    command. This helper is the only path that may handle clipboard text.
    """

    return redact_text(clipboard_text)

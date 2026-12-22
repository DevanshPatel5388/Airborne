"""Replace sensitive spans with a fixed placeholder."""

from __future__ import annotations

from airborne.privacy.patterns import find_spans

PLACEHOLDERS = {
    "card": "[hidden: card]",
    "sin": "[hidden: sin]",
    "iban": "[hidden: iban]",
    "bank": "[hidden: bank]",
    "password": "[hidden: password]",
    "code": "[hidden: code]",
    "key": "[hidden: key]",
}


def hide_text(text: str) -> str:
    """Return ``text`` with sensitive spans replaced. The original is not kept."""

    if not text:
        return text
    spans = find_spans(text)
    if not spans:
        return text
    pieces: list[str] = []
    cursor = 0
    for start, end, kind in spans:
        pieces.append(text[cursor:start])
        pieces.append(PLACEHOLDERS[kind])
        cursor = end
    pieces.append(text[cursor:])
    return "".join(pieces)


def task_has_private_data(text: str) -> bool:
    """Return True when the user's own task contains a hidden category."""

    return bool(find_spans(text or ""))

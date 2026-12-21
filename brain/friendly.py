"""One friendly message and one fix for common Airborne failures."""

from __future__ import annotations

MESSAGES = {
    "quota": (
        "Free quota used up for now.",
        "Wait for the free limit to reset, or enable another free provider in Settings.",
    ),
    "invalid_key": (
        "That free API key was rejected.",
        "Open Getting started and paste a new free key.",
    ),
    "offline": (
        "Airborne cannot reach the free provider.",
        "Check the network connection, then start the task again.",
    ),
    "tesseract": (
        "Tesseract OCR is missing, so screen frames stay on this computer.",
        "Install Tesseract and confirm airborne doctor finds it.",
    ),
    "hotkey": (
        "A global hotkey could not be registered.",
        "Close the app that owns the shortcut, or change the hotkey in Settings.",
    ),
}


def friendly_error(kind: str) -> tuple[str, str]:
    """Return the message and the single fix for ``kind``."""

    return MESSAGES.get(
        kind,
        ("Airborne hit a problem.", "Open Help and run the self-test."),
    )

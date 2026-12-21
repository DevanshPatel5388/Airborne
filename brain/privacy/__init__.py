"""Privacy pipeline: blank secrets locally before logs or any provider."""

from brain.privacy.blocklist import load_blocklist, matches_blocklist
from brain.privacy.pipeline import filter_payload
from brain.privacy.text import redact_clipboard_for_paste, redact_text
from brain.privacy.types import (
    AccessibleNode,
    FrameInput,
    OcrSpan,
    PrivacyResult,
    Rect,
    TextBundle,
    WindowInfo,
)

__all__ = [
    "AccessibleNode",
    "FrameInput",
    "OcrSpan",
    "PrivacyResult",
    "Rect",
    "TextBundle",
    "WindowInfo",
    "filter_payload",
    "load_blocklist",
    "matches_blocklist",
    "redact_clipboard_for_paste",
    "redact_text",
]

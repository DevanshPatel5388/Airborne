"""Local OCR for frame redaction. Uses Tesseract when it is installed."""

from __future__ import annotations

import shutil
from io import BytesIO

from PIL import Image

from brain.privacy.types import OcrSpan, Rect

TESSERACT_MISSING = (
    "WARNING: Tesseract missing, so frame redaction is OFF and cloud "
    "providers will be blocked until it is installed"
)
LOCAL_FRAME_PROVIDERS = frozenset({"", "demo", "local", "mock"})


def tesseract_available() -> bool:
    """Return True if pytesseract can talk to a local Tesseract binary."""

    return tesseract_info() is not None


def tesseract_info() -> tuple[str, str] | None:
    """Return the Tesseract path and version, or None if it is missing."""

    path = shutil.which("tesseract")
    try:
        import pytesseract

        version = str(pytesseract.get_tesseract_version())
    except Exception:
        return None
    return (path or "tesseract", version)


def frames_allowed_for(provider_name: str) -> bool:
    """Return True if frames may be sent to this provider.

    Args:
        provider_name: Active provider id. Local and demo planners stay allowed
            when Tesseract is missing. Cloud providers fail closed.
    """

    if tesseract_available():
        return True
    return provider_name in LOCAL_FRAME_PROVIDERS


def ocr_image(image_png: bytes) -> list[OcrSpan]:
    """Run local OCR and return word spans.

    Args:
        image_png: PNG or JPEG bytes.

    Returns:
        OCR spans. Empty if Tesseract is not installed.
    """

    if not tesseract_available():
        return []
    import pytesseract

    image = Image.open(BytesIO(image_png)).convert("RGB")
    data = pytesseract.image_to_data(image, output_type=pytesseract.Output.DICT)
    spans: list[OcrSpan] = []
    count = len(data.get("text", []))
    for index in range(count):
        text = str(data["text"][index]).strip()
        if not text:
            continue
        spans.append(
            OcrSpan(
                text=text,
                bounds=Rect(
                    int(data["left"][index]),
                    int(data["top"][index]),
                    int(data["width"][index]),
                    int(data["height"][index]),
                ),
            )
        )
    return spans

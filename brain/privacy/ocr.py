"""Local OCR for frame redaction. Uses Tesseract when it is installed."""

from __future__ import annotations

from io import BytesIO

from PIL import Image

from brain.privacy.types import OcrSpan, Rect


def tesseract_available() -> bool:
    """Return True if pytesseract can talk to a local Tesseract binary."""

    try:
        import pytesseract

        pytesseract.get_tesseract_version()
    except Exception:
        return False
    return True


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

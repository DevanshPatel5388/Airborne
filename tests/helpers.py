"""Test helpers that build fake secrets at runtime so they are not committed."""

from __future__ import annotations

from io import BytesIO

from PIL import Image, ImageDraw


def fake_card() -> str:
    """Visa test number that passes Luhn."""

    return "4111111111111111"


def fake_card_spaced() -> str:
    return "4111 1111 1111 1111"


def invalid_luhn_card() -> str:
    return "4111111111111112"


def fake_iban() -> str:
    return "GB82 WEST 1234 5698 7654 32"


def fake_openai_key() -> str:
    return "sk-" + ("A" * 24)


def fake_github_key() -> str:
    return "ghp_" + ("B" * 24)


def fake_aws_key() -> str:
    return "AKIA" + ("C" * 16)


def fake_jwt() -> str:
    return "eyJ" + ("a" * 12) + "." + ("b" * 12) + "." + ("c" * 12)


def fake_password() -> str:
    return "correct-horse-battery"


def png_bytes(
    width: int = 240,
    height: int = 80,
    color: tuple[int, int, int] = (255, 255, 255),
) -> bytes:
    image = Image.new("RGB", (width, height), color)
    buffer = BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()


def png_with_text(text: str, width: int = 480, height: int = 80) -> bytes:
    image = Image.new("RGB", (width, height), (255, 255, 255))
    draw = ImageDraw.Draw(image)
    draw.text((8, 28), text, fill=(0, 0, 0))
    buffer = BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()


def pixel(png: bytes, x: int, y: int) -> tuple[int, int, int]:
    image = Image.open(BytesIO(png)).convert("RGB")
    return image.getpixel((x, y))

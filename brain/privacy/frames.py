"""Image operations: blank regions, Protected placeholder, private-mode mask."""

from __future__ import annotations

from io import BytesIO

from PIL import Image, ImageDraw, ImageFont

from brain.privacy.types import Rect, WindowInfo

PROTECTED_LABEL = "Protected"


def load_image(image_png: bytes) -> Image.Image:
    """Decode PNG or JPEG bytes to an RGB image."""

    return Image.open(BytesIO(image_png)).convert("RGB")


def budget_frame(
    image_png: bytes,
    *,
    windows: list[WindowInfo] | None = None,
    max_edge_px: int = 768,
    jpeg_quality: int = 70,
) -> bytes:
    """Crop to the focused window, downscale, and encode as JPEG.

    Args:
        image_png: Source frame.
        windows: Visible windows. The focused window is cropped when present.
        max_edge_px: Longest edge after downscale.
        jpeg_quality: JPEG quality.
    """

    image = load_image(image_png)
    focused = next((window for window in windows or [] if window.focused and window.bounds), None)
    if focused and focused.bounds is not None:
        clipped = focused.bounds.clamp(image.width, image.height)
        if clipped.w > 0 and clipped.h > 0:
            image = image.crop(
                (clipped.x, clipped.y, clipped.x + clipped.w, clipped.y + clipped.h)
            )
    longest = max(image.size)
    if longest > max_edge_px:
        scale = max_edge_px / longest
        image = image.resize(
            (max(1, int(image.width * scale)), max(1, int(image.height * scale)))
        )
    buffer = BytesIO()
    image.save(buffer, format="JPEG", quality=jpeg_quality)
    return buffer.getvalue()


def dump_png(image: Image.Image) -> bytes:
    """Encode an image as PNG bytes."""

    buffer = BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()


def blank_rects(image: Image.Image, rects: list[Rect]) -> Image.Image:
    """Paint black rectangles over ``rects``."""

    canvas = image.copy()
    draw = ImageDraw.Draw(canvas)
    width, height = canvas.size
    for rect in rects:
        clipped = rect.clamp(width, height)
        if clipped.w <= 0 or clipped.h <= 0:
            continue
        draw.rectangle(
            [clipped.x, clipped.y, clipped.x + clipped.w - 1, clipped.y + clipped.h - 1],
            fill=(0, 0, 0),
        )
    return canvas


def protected_placeholder(width: int, height: int) -> Image.Image:
    """Return a black frame labelled Protected."""

    image = Image.new("RGB", (max(1, width), max(1, height)), (0, 0, 0))
    draw = ImageDraw.Draw(image)
    font = ImageFont.load_default()
    text = PROTECTED_LABEL
    bbox = draw.textbbox((0, 0), text, font=font)
    text_w = bbox[2] - bbox[0]
    text_h = bbox[3] - bbox[1]
    x = max(0, (image.width - text_w) // 2)
    y = max(0, (image.height - text_h) // 2)
    draw.text((x, y), text, fill=(230, 238, 255), font=font)
    return image


def mask_outside_app(
    image: Image.Image,
    windows: list[WindowInfo],
    app_name: str,
) -> Image.Image:
    """Keep only windows that belong to ``app_name``; black out the rest."""

    masked = Image.new("RGB", image.size, (0, 0, 0))
    target = app_name.strip().lower()
    width, height = image.size
    for window in windows:
        if window.bounds is None:
            continue
        names = f"{window.app_name} {window.title}".lower()
        if target not in names:
            continue
        clipped = window.bounds.clamp(width, height)
        if clipped.w <= 0 or clipped.h <= 0:
            continue
        crop = image.crop(
            (clipped.x, clipped.y, clipped.x + clipped.w, clipped.y + clipped.h)
        )
        masked.paste(crop, (clipped.x, clipped.y))
    return masked

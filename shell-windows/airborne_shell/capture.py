"""Frame-diff capture. Uses mss on Windows; a fake backend in tests."""

from __future__ import annotations

from dataclasses import dataclass
from io import BytesIO

from brain.privacy.types import Rect
from PIL import Image


@dataclass
class CaptureBackend:
    """Produces frames only when capture is on and the image changed."""

    last: bytes | None = None

    def grab(self, *, enabled: bool, frame: bytes | None = None) -> bytes | None:
        if not enabled:
            return None
        current = frame if frame is not None else _blank_png()
        if self.last == current:
            return None
        self.last = current
        return current


def _blank_png() -> bytes:
    image = Image.new("RGB", (16, 16), (11, 18, 32))
    buffer = BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()


def grab_windows(*, max_edge: int = 1024, crop: Rect | None = None) -> bytes:
    """Capture the primary monitor with mss, optionally crop and downscale."""

    import mss

    with mss.mss() as sct:
        raw = sct.grab(sct.monitors[1])
        image = Image.frombytes("RGB", raw.size, raw.rgb)
    if crop is not None:
        clipped = crop.clamp(image.width, image.height)
        if clipped.w > 0 and clipped.h > 0:
            image = image.crop(
                (clipped.x, clipped.y, clipped.x + clipped.w, clipped.y + clipped.h)
            )
    image = downscale(image, max_edge)
    buffer = BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()


def downscale(image: Image.Image, max_edge: int) -> Image.Image:
    """Shrink so the longest edge is at most ``max_edge``."""

    longest = max(image.size)
    if longest <= max_edge:
        return image
    scale = max_edge / float(longest)
    size = (max(1, int(image.width * scale)), max(1, int(image.height * scale)))
    return image.resize(size)

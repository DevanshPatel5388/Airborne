"""Frame-diff capture. Uses mss on Windows; a fake backend in tests."""

from __future__ import annotations

from dataclasses import dataclass
from io import BytesIO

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


def grab_windows() -> bytes:
    """Capture the primary monitor with mss. Windows only."""

    import mss

    with mss.mss() as sct:
        raw = sct.grab(sct.monitors[1])
        image = Image.frombytes("RGB", raw.size, raw.rgb)
        buffer = BytesIO()
        image.save(buffer, format="PNG")
        return buffer.getvalue()

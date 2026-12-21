"""Shared types for the privacy pipeline."""

from __future__ import annotations

from dataclasses import dataclass, field


@dataclass(frozen=True)
class Rect:
    """Axis-aligned rectangle in screenshot pixels."""

    x: int
    y: int
    w: int
    h: int

    def clamp(self, width: int, height: int) -> Rect:
        """Return this rectangle clipped to the image bounds."""

        x = max(0, self.x)
        y = max(0, self.y)
        r = min(width, self.x + self.w)
        b = min(height, self.y + self.h)
        return Rect(x, y, max(0, r - x), max(0, b - y))


@dataclass(frozen=True)
class AccessibleNode:
    """One accessibility node from UI Automation or the macOS AX tree."""

    role: str
    name: str = ""
    value: str = ""
    bounds: Rect | None = None
    is_password: bool = False
    enabled: bool = True
    focused: bool = False
    element_id: int = 0


@dataclass(frozen=True)
class WindowInfo:
    """A visible window that may be matched against the blocklist."""

    title: str
    app_name: str = ""
    url: str = ""
    bounds: Rect | None = None
    focused: bool = False


@dataclass(frozen=True)
class OcrSpan:
    """One OCR word or line with a bounding box."""

    text: str
    bounds: Rect


@dataclass
class FrameInput:
    """One captured frame plus the metadata the privacy pipeline needs."""

    image_png: bytes
    window_title: str = ""
    app_name: str = ""
    url: str = ""
    nodes: list[AccessibleNode] = field(default_factory=list)
    windows: list[WindowInfo] = field(default_factory=list)
    ocr_spans: list[OcrSpan] | None = None
    private_mode_app: str | None = None


@dataclass
class TextBundle:
    """Text payloads that must be redacted before logs or the provider."""

    accessibility: str = ""
    clipboard: str = ""
    notes: str = ""
    tool_output: str = ""
    extra: str = ""


@dataclass
class PrivacyResult:
    """Sanitized frame and text, plus flags for the rest of the brain."""

    image_png: bytes
    accessibility: str
    clipboard: str
    notes: str
    tool_output: str
    extra: str
    protected: bool
    pause_actions: bool
    findings: list[str]
    placeholder: str | None = None

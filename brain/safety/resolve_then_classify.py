"""Resolve element targets, then classify. Every planner path uses this."""

from __future__ import annotations

import re
from collections.abc import Callable
from dataclasses import dataclass
from io import BytesIO

from brain.planner.elements import ELEMENT_RE, resolve_element
from brain.privacy.ocr import ocr_image
from brain.privacy.types import AccessibleNode, Rect
from brain.safety.gate import GateDecision, TaskGate, classify

CLICK_POINT_RE = re.compile(
    r'^(click|double|right)\s+(\d+)\s+(\d+)(?:\s+"([^"]*)")?\s*$',
    re.I,
)
CLOSE_CLICK_RE = re.compile(r'^(?:click|double|right)\b.*"close"\s*$', re.I)
ALT_F4_RE = re.compile(r"^press\s+alt\s*\+\s*f4\s*$", re.I)


@dataclass(frozen=True)
class ResolvedDecision:
    """A command after local target resolution, plus its gate decision."""

    command: str
    decision: GateDecision


def resolve_then_classify(
    command: str,
    nodes: list[AccessibleNode] | None = None,
    *,
    screen_text: str = "",
    focused_name: str = "",
    last_click_label: str = "",
    protected: bool = False,
    focused_secure: bool = False,
    gate: TaskGate | None = None,
    window_title: str = "",
    image_png: bytes | None = None,
    ocr_label: Callable[[bytes, Rect], str] | None = None,
) -> ResolvedDecision:
    """Resolve ``element:N`` and unnamed clicks, then classify the result.

    Args:
        command: One planner, skill, MCP, or shell command line.
        nodes: Current accessibility nodes. Element IDs are session-local.
        screen_text: Untrusted on-screen text.
        focused_name: Accessible name of the focused element.
        last_click_label: Label of the last clicked control.
        protected: True when the current window is on the privacy blocklist.
        focused_secure: True when the focused field is a password field.
        gate: Optional task gate. A fresh gate is used when omitted.
        window_title: Current window title, used for unsaved-change closes.
        image_png: Optional frame used to OCR an unnamed control.
        ocr_label: Optional OCR helper. Defaults to local Tesseract.
    """

    nodes = nodes or []
    active = gate if gate is not None else TaskGate()
    resolved, missing = _resolve_command(
        command,
        nodes,
        image_png=image_png,
        ocr_label=ocr_label,
    )
    if missing:
        decision = GateDecision(
            "confirm",
            "element not found",
            category="unknown",
            injection_suspected=active.injection_suspected,
        )
        return ResolvedDecision(command.strip(), decision)

    decision = classify(
        resolved,
        screen_text=screen_text,
        focused_name=focused_name,
        last_click_label=last_click_label,
        protected=protected,
        focused_secure=focused_secure,
        gate=active,
    )
    if decision.verdict == "safe" and _unsaved_close(resolved, window_title):
        decision = GateDecision(
            "confirm",
            "closing a window with unsaved changes needs confirmation",
            category="destructive",
            injection_suspected=decision.injection_suspected,
        )
    if (
        decision.verdict == "safe"
        and _unnamed_click(resolved)
        and (protected or active.injection_suspected or decision.injection_suspected)
    ):
        decision = GateDecision(
            "confirm",
            "unnamed control needs confirmation",
            category="unknown",
            injection_suspected=active.injection_suspected or decision.injection_suspected,
        )
    return ResolvedDecision(resolved, decision)


def _resolve_command(
    command: str,
    nodes: list[AccessibleNode],
    *,
    image_png: bytes | None,
    ocr_label: Callable[[bytes, Rect], str] | None,
) -> tuple[str, bool]:
    line = command.strip()
    if ELEMENT_RE.search(line):
        resolved = resolve_element(line, nodes)
        if ELEMENT_RE.search(resolved):
            return line, True
        line = resolved
    point = CLICK_POINT_RE.match(line)
    if point and not (point.group(4) or "").strip():
        labelled = _label_unnamed_click(line, point, nodes, image_png, ocr_label)
        return labelled, False
    return line, False


def _label_unnamed_click(
    line: str,
    point: re.Match[str],
    nodes: list[AccessibleNode],
    image_png: bytes | None,
    ocr_label: Callable[[bytes, Rect], str] | None,
) -> str:
    x = int(point.group(2))
    y = int(point.group(3))
    node = _node_at(nodes, x, y)
    label = (node.name if node is not None else "").strip()
    bounds = node.bounds if node is not None else Rect(max(0, x - 20), max(0, y - 10), 40, 20)
    if not label and image_png and bounds is not None:
        reader = ocr_label or _ocr_label
        label = reader(image_png, bounds).strip()
    if not label:
        return line
    return f'{point.group(1)} {x} {y} "{label}"'


def _node_at(nodes: list[AccessibleNode], x: int, y: int) -> AccessibleNode | None:
    for node in nodes:
        bounds = node.bounds
        if bounds is None:
            continue
        if bounds.x <= x <= bounds.x + bounds.w and bounds.y <= y <= bounds.y + bounds.h:
            return node
    return None


def _ocr_label(image_png: bytes, bounds: Rect) -> str:
    try:
        from PIL import Image
    except Exception:
        return ""
    try:
        image = Image.open(BytesIO(image_png)).convert("RGB")
    except Exception:
        return ""
    crop = bounds.clamp(image.width, image.height)
    if crop.w <= 0 or crop.h <= 0:
        return ""
    piece = image.crop((crop.x, crop.y, crop.x + crop.w, crop.y + crop.h))
    buffer = BytesIO()
    piece.save(buffer, format="PNG")
    words = [span.text for span in ocr_image(buffer.getvalue()) if span.text.strip()]
    return " ".join(words)


def _unsaved_close(command: str, window_title: str) -> bool:
    if not _unsaved_title(window_title):
        return False
    return bool(ALT_F4_RE.match(command.strip()) or CLOSE_CLICK_RE.match(command.strip()))


def _unsaved_title(title: str) -> bool:
    lowered = title.lower()
    return "*" in title or "unsaved" in lowered or "untitled" in lowered


def _unnamed_click(command: str) -> bool:
    point = CLICK_POINT_RE.match(command.strip())
    return bool(point and not (point.group(4) or "").strip())

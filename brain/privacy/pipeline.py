"""Run the privacy pipeline on every frame and text payload.

This runs before anything can reach a provider and before local logs.
"""

from __future__ import annotations

from brain.privacy.blocklist import (
    Blocklist,
    any_window_blocked,
    load_blocklist,
    matches_blocklist,
)
from brain.privacy.fields import accessibility_dump, secure_field_bounds
from brain.privacy.frames import (
    blank_rects,
    dump_png,
    load_image,
    mask_outside_app,
    protected_placeholder,
)
from brain.privacy.ocr import ocr_image
from brain.privacy.patterns import find_sensitive_spans
from brain.privacy.text import redact_text
from brain.privacy.types import FrameInput, OcrSpan, PrivacyResult, Rect, TextBundle


def filter_payload(
    frame: FrameInput,
    texts: TextBundle | None = None,
    *,
    blocklist: Blocklist | None = None,
    run_ocr: bool = True,
) -> PrivacyResult:
    """Sanitize one frame and its related text.

    Args:
        frame: Captured image plus window and accessibility metadata.
        texts: Extra text payloads. Accessibility text is rebuilt from nodes
            when this is omitted.
        blocklist: Optional override. Defaults to the packaged list.
        run_ocr: When True and ``frame.ocr_spans`` is None, run local OCR.

    Returns:
        Redacted image and text. ``protected`` is True when the whole frame
        was replaced. ``pause_actions`` is True in that case so the agent
        does not act in a sensitive window.
    """

    texts = texts or TextBundle()
    rules = blocklist or load_blocklist()
    findings: list[str] = []

    image = load_image(frame.image_png)
    width, height = image.size

    blocked = matches_blocklist(
        rules,
        window_title=frame.window_title,
        app_name=frame.app_name,
        url=frame.url,
    ) or any_window_blocked(rules, frame.windows)

    accessibility_source = texts.accessibility or accessibility_dump(frame.nodes)

    if frame.private_mode_app:
        image = mask_outside_app(image, frame.windows, frame.private_mode_app)
        findings.append("private_mode")

    if blocked:
        placeholder = protected_placeholder(width, height)
        redacted_access, access_kinds = redact_text(accessibility_source)
        findings.extend(access_kinds)
        findings.append("protected_surface")
        return _finish(
            image_png=dump_png(placeholder),
            accessibility=redacted_access,
            texts=texts,
            protected=True,
            pause_actions=True,
            findings=findings,
            placeholder="Protected",
        )

    password_boxes = secure_field_bounds(frame.nodes)
    if password_boxes:
        image = blank_rects(image, password_boxes)
        findings.append("secure_field")

    spans = frame.ocr_spans
    if spans is None and run_ocr:
        spans = ocr_image(dump_png(image))
    spans = spans or []

    ocr_boxes, ocr_kinds = _sensitive_ocr_boxes(spans)
    if ocr_boxes:
        image = blank_rects(image, ocr_boxes)
        findings.extend(ocr_kinds)

    redacted_access, access_kinds = redact_text(accessibility_source)
    findings.extend(access_kinds)

    return _finish(
        image_png=dump_png(image),
        accessibility=redacted_access,
        texts=texts,
        protected=False,
        pause_actions=False,
        findings=findings,
        placeholder=None,
    )


def _sensitive_ocr_boxes(spans: list[OcrSpan]) -> tuple[list[Rect], list[str]]:
    joined = " ".join(span.text for span in spans)
    spans_found = find_sensitive_spans(joined)
    if not spans_found:
        # Also scan each span on its own so a single token still matches.
        boxes: list[Rect] = []
        kinds: list[str] = []
        for span in spans:
            local = find_sensitive_spans(span.text)
            if local:
                boxes.append(span.bounds)
                kinds.extend(kind for _, _, kind in local)
        return boxes, kinds

    boxes = []
    kinds = [kind for _, _, kind in spans_found]
    cursor = 0
    offsets: list[tuple[int, int, OcrSpan]] = []
    for span in spans:
        start = cursor
        end = cursor + len(span.text)
        offsets.append((start, end, span))
        cursor = end + 1
    for start, end, _kind in spans_found:
        for span_start, span_end, span in offsets:
            if span_end <= start or span_start >= end:
                continue
            boxes.append(span.bounds)
    return boxes, kinds


def _finish(
    *,
    image_png: bytes,
    accessibility: str,
    texts: TextBundle,
    protected: bool,
    pause_actions: bool,
    findings: list[str],
    placeholder: str | None,
) -> PrivacyResult:
    clipboard, clip_kinds = redact_text(texts.clipboard)
    notes, note_kinds = redact_text(texts.notes)
    tool_output, tool_kinds = redact_text(texts.tool_output)
    extra, extra_kinds = redact_text(texts.extra)
    findings = [*findings, *clip_kinds, *note_kinds, *tool_kinds, *extra_kinds]
    return PrivacyResult(
        image_png=image_png,
        accessibility=accessibility,
        clipboard=clipboard,
        notes=notes,
        tool_output=tool_output,
        extra=extra,
        protected=protected,
        pause_actions=pause_actions,
        findings=findings,
        placeholder=placeholder,
    )

"""Shared HTTP helpers for provider clients. All calls go through egress."""

from __future__ import annotations

import base64
import json
from collections.abc import Iterator
from typing import Any

from brain.net.egress import EgressGuard
from brain.providers.base import ChatResult


def image_data_url(image: bytes) -> str:
    """Return a data URL for a JPEG or PNG payload."""

    kind = "png" if image.startswith(b"\x89PNG") else "jpeg"
    encoded = base64.b64encode(image).decode("ascii")
    return f"data:image/{kind};base64,{encoded}"


def post_json(
    guard: EgressGuard,
    url: str,
    headers: dict[str, str],
    body: dict[str, Any],
) -> dict[str, Any]:
    """POST JSON through the egress allowlist and parse the response."""

    response = guard.post(url, headers=headers, json=body)
    response.raise_for_status()
    data = response.json()
    if not isinstance(data, dict):
        raise ValueError("provider returned a non-object JSON body")
    return data


def stream_lines(
    guard: EgressGuard,
    url: str,
    headers: dict[str, str],
    body: dict[str, Any],
) -> Iterator[str]:
    """POST a streaming request and yield decoded text lines."""

    with guard.stream("POST", url, headers=headers, json=body) as response:
        response.raise_for_status()
        for line in response.iter_lines():
            if line:
                yield line


def usage_from(data: dict[str, Any]) -> tuple[int, int]:
    """Read token usage from common provider response shapes."""

    usage = data.get("usage") or data.get("usageMetadata") or {}
    if not isinstance(usage, dict):
        return 0, 0
    inp = int(
        usage.get("prompt_tokens")
        or usage.get("input_tokens")
        or usage.get("promptTokenCount")
        or 0
    )
    out = int(
        usage.get("completion_tokens")
        or usage.get("output_tokens")
        or usage.get("candidatesTokenCount")
        or 0
    )
    return inp, out


def parse_sse_text(lines: Iterator[str]) -> Iterator[str]:
    """Yield text deltas from OpenAI-style SSE lines."""

    for line in lines:
        if line.startswith("data:"):
            payload = line[5:].strip()
            if payload == "[DONE]":
                break
            try:
                data = json.loads(payload)
            except json.JSONDecodeError:
                continue
            choices = data.get("choices") or []
            if choices:
                delta = choices[0].get("delta") or {}
                text = delta.get("content")
                if text:
                    yield str(text)
            text = data.get("text")
            if text:
                yield str(text)


def collect_stream(chunks: Iterator[str]) -> ChatResult:
    """Collect a text stream into a ChatResult."""

    parts = list(chunks)
    text = "".join(parts)
    return ChatResult(text=text, chunks=parts, output_tokens=max(1, len(text) // 4))

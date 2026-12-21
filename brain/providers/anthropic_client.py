"""Anthropic Messages API client."""

from __future__ import annotations

import base64
from collections.abc import Iterator
from typing import Any

from brain.net.egress import EgressGuard
from brain.providers.base import ChatMessage, ChatResult
from brain.providers.http import collect_stream, post_json, stream_lines, usage_from


class AnthropicProvider:
    """Thin Anthropic Messages client."""

    name = "anthropic"

    def __init__(self, *, guard: EgressGuard, api_key: str, model: str) -> None:
        self.guard = guard
        self.api_key = api_key
        self.model = model
        self.base_url = "https://api.anthropic.com/v1"

    def chat(
        self,
        messages: list[ChatMessage],
        images: list[bytes] | None = None,
        stream: bool = False,
    ) -> ChatResult | Iterator[str]:
        body = self._body(messages, images or [], stream)
        headers = {
            "x-api-key": self.api_key,
            "anthropic-version": "2023-06-01",
            "Content-Type": "application/json",
        }
        url = f"{self.base_url}/messages"
        if stream:
            return self._stream(url, headers, body)
        data = post_json(self.guard, url, headers, body)
        text = "".join(
            str(block.get("text") or "")
            for block in data.get("content") or []
            if isinstance(block, dict)
        )
        inp, out = usage_from(data)
        return ChatResult(text=text, input_tokens=inp, output_tokens=out)

    def transcribe(self, audio: bytes) -> str:
        raise RuntimeError("Anthropic speech-to-text is not used; keep OS speech on")

    def _stream(self, url: str, headers: dict[str, str], body: dict[str, Any]) -> Iterator[str]:
        for line in stream_lines(self.guard, url, headers, body):
            if "text_delta" in line or '"text"' in line:
                yield line

    def _body(
        self,
        messages: list[ChatMessage],
        images: list[bytes],
        stream: bool,
    ) -> dict[str, Any]:
        system = ""
        packed: list[dict[str, Any]] = []
        for message in messages:
            if message.role == "system":
                system = message.content
                continue
            content: list[dict[str, Any]] = [{"type": "text", "text": message.content}]
            role = "assistant" if message.role == "assistant" else "user"
            packed.append({"role": role, "content": content})
        if images and packed:
            for image in images:
                packed[-1]["content"].append(
                    {
                        "type": "image",
                        "source": {
                            "type": "base64",
                            "media_type": (
                                "image/png" if image.startswith(b"\x89PNG") else "image/jpeg"
                            ),
                            "data": base64.b64encode(image).decode("ascii"),
                        },
                    }
                )
        body: dict[str, Any] = {
            "model": self.model,
            "max_tokens": 1024,
            "messages": packed,
            "stream": stream,
        }
        if system:
            body["system"] = system
        return body


def collect_if_stream(result: ChatResult | Iterator[str]) -> ChatResult:
    """Normalize a stream iterator into a ChatResult."""

    if isinstance(result, ChatResult):
        return result
    return collect_stream(result)

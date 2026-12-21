"""Google Gemini generateContent client."""

from __future__ import annotations

import base64
from collections.abc import Iterator
from typing import Any

from brain.net.egress import EgressGuard
from brain.providers.base import ChatMessage, ChatResult
from brain.providers.http import collect_stream, post_json, usage_from


class GeminiProvider:
    """Thin Gemini client. The API key is sent as a header, not a query string."""

    name = "gemini"

    def __init__(self, *, guard: EgressGuard, api_key: str, model: str) -> None:
        self.guard = guard
        self.api_key = api_key
        self.model = model
        self.base_url = "https://generativelanguage.googleapis.com/v1beta"

    def chat(
        self,
        messages: list[ChatMessage],
        images: list[bytes] | None = None,
        stream: bool = False,
    ) -> ChatResult | Iterator[str]:
        body = self._body(messages, images or [])
        headers = {"Content-Type": "application/json", "x-goog-api-key": self.api_key}
        url = f"{self.base_url}/models/{self.model}:generateContent"
        data = post_json(self.guard, url, headers, body)
        text = _gemini_text(data)
        inp, out = usage_from(data)
        result = ChatResult(text=text, input_tokens=inp, output_tokens=out)
        if stream:
            return iter(text.splitlines(keepends=True) or [text])
        return result

    def transcribe(self, audio: bytes) -> str:
        raise RuntimeError("Gemini speech-to-text is not used; keep OS speech on")

    def _body(self, messages: list[ChatMessage], images: list[bytes]) -> dict[str, Any]:
        contents: list[dict[str, Any]] = []
        system = ""
        for message in messages:
            if message.role == "system":
                system = message.content
                continue
            parts: list[dict[str, Any]] = [{"text": message.content}]
            contents.append(
                {
                    "role": "user" if message.role != "assistant" else "model",
                    "parts": parts,
                }
            )
        if images and contents:
            for image in images:
                contents[-1]["parts"].append(
                    {
                        "inline_data": {
                            "mime_type": (
                                "image/png" if image.startswith(b"\x89PNG") else "image/jpeg"
                            ),
                            "data": base64.b64encode(image).decode("ascii"),
                        }
                    }
                )
        body: dict[str, Any] = {"contents": contents}
        if system:
            body["systemInstruction"] = {"parts": [{"text": system}]}
        return body


def _gemini_text(data: dict[str, Any]) -> str:
    candidates = data.get("candidates") or []
    if not candidates:
        return ""
    parts = ((candidates[0].get("content") or {}).get("parts")) or []
    return "".join(str(part.get("text") or "") for part in parts if isinstance(part, dict))


def collect_if_stream(result: ChatResult | Iterator[str]) -> ChatResult:
    """Normalize a stream iterator into a ChatResult."""

    if isinstance(result, ChatResult):
        return result
    return collect_stream(result)

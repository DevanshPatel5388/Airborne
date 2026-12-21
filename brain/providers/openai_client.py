"""OpenAI and OpenAI-compatible chat clients."""

from __future__ import annotations

from collections.abc import Iterator
from typing import Any

from brain.net.egress import EgressGuard
from brain.providers.base import ChatMessage, ChatResult
from brain.providers.http import (
    collect_stream,
    image_data_url,
    parse_sse_text,
    post_json,
    stream_lines,
    usage_from,
)


class OpenAICompatibleProvider:
    """Thin client for OpenAI, OpenRouter, and generic compatible endpoints."""

    def __init__(
        self,
        *,
        name: str,
        guard: EgressGuard,
        api_key: str,
        model: str,
        base_url: str,
    ) -> None:
        self.name = name
        self.guard = guard
        self.api_key = api_key
        self.model = model
        self.base_url = base_url.rstrip("/")

    def chat(
        self,
        messages: list[ChatMessage],
        images: list[bytes] | None = None,
        stream: bool = False,
    ) -> ChatResult | Iterator[str]:
        if images:
            from brain.providers.free_guard import model_has_vision

            if not model_has_vision(self.name, self.model):
                raise RuntimeError(f"{self.name} model {self.model} is text-only; images refused")
        body = self._body(messages, images or [], stream)
        url = f"{self.base_url}/chat/completions"
        headers = {
            "Authorization": f"Bearer {self.api_key}",
            "Content-Type": "application/json",
        }
        if stream:
            return parse_sse_text(stream_lines(self.guard, url, headers, body))
        data = post_json(self.guard, url, headers, body)
        text = str(((data.get("choices") or [{}])[0].get("message") or {}).get("content") or "")
        inp, out = usage_from(data)
        return ChatResult(text=text, input_tokens=inp, output_tokens=out)

    def transcribe(self, audio: bytes) -> str:
        if self.name != "groq":
            raise RuntimeError("cloud speech is only available through free Groq Whisper")
        from brain.providers.free_guard import assert_free_model

        model = assert_free_model("groq", "whisper-large-v3-turbo")
        url = f"{self.base_url}/audio/transcriptions"
        headers = {"Authorization": f"Bearer {self.api_key}"}
        response = self.guard.post(
            url,
            headers=headers,
            files={"file": ("speech.wav", audio, "audio/wav")},
            data={"model": model, "response_format": "json"},
        )
        response.raise_for_status()
        payload = response.json()
        return str(payload.get("text") or "")

    def _body(
        self,
        messages: list[ChatMessage],
        images: list[bytes],
        stream: bool,
    ) -> dict[str, Any]:
        packed: list[dict[str, Any]] = []
        for index, message in enumerate(messages):
            if index == len(messages) - 1 and images and message.role == "user":
                content: list[dict[str, Any]] = [{"type": "text", "text": message.content}]
                for image in images:
                    content.append(
                        {"type": "image_url", "image_url": {"url": image_data_url(image)}}
                    )
                packed.append({"role": message.role, "content": content})
            else:
                packed.append({"role": message.role, "content": message.content})
        return {"model": self.model, "messages": packed, "stream": stream}


def collect_if_stream(result: ChatResult | Iterator[str]) -> ChatResult:
    """Normalize a stream iterator into a ChatResult."""

    if isinstance(result, ChatResult):
        return result
    return collect_stream(result)

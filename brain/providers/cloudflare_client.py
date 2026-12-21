"""Cloudflare Workers AI client. Uses the free daily neuron allowance only."""

from __future__ import annotations

from collections.abc import Iterator
from typing import Any

from brain.net.egress import EgressGuard
from brain.providers.base import ChatMessage, ChatResult
from brain.providers.http import post_json


class CloudflareProvider:
    """Thin Workers AI client for text and vision models."""

    name = "cloudflare"

    def __init__(
        self,
        *,
        guard: EgressGuard,
        api_key: str,
        model: str,
        account_id: str,
    ) -> None:
        self.guard = guard
        self.api_key = api_key
        self.model = model
        self.account_id = account_id

    def chat(
        self,
        messages: list[ChatMessage],
        images: list[bytes] | None = None,
        stream: bool = False,
    ) -> ChatResult | Iterator[str]:
        if not self.account_id:
            raise ValueError("cloudflare_account_id is required")
        url = (
            "https://api.cloudflare.com/client/v4/accounts/"
            f"{self.account_id}/ai/run/{self.model}"
        )
        headers = {
            "Authorization": f"Bearer {self.api_key}",
            "Content-Type": "application/json",
        }
        body: dict[str, Any] = {
            "messages": [{"role": item.role, "content": item.content} for item in messages],
        }
        if images:
            body["image"] = list(images[0])
        data = post_json(self.guard, url, headers, body)
        text = _cloudflare_text(data)
        result = ChatResult(text=text)
        if stream:
            return iter(text.splitlines(keepends=True) or [text])
        return result

    def transcribe(self, audio: bytes) -> str:
        raise RuntimeError("Cloudflare speech is off; keep OS speech on")


def _cloudflare_text(data: dict[str, Any]) -> str:
    result = data.get("result")
    if isinstance(result, dict):
        return str(result.get("response") or result.get("text") or "")
    return str(data.get("response") or "")

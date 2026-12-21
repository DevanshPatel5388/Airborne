"""Offline mock provider for tests. Records payloads and never uses the network."""

from __future__ import annotations

from collections.abc import Iterator

from brain.providers.base import ChatMessage, ChatResult


class MockProvider:
    """Deterministic provider used by tests and dry local runs."""

    name = "mock"

    def __init__(self, reply: str = 'say "Keshav is ready"\ndone "ok"') -> None:
        self.reply = reply
        self.payloads: list[dict[str, object]] = []
        self.paused = False

    def chat(
        self,
        messages: list[ChatMessage],
        images: list[bytes] | None = None,
        stream: bool = False,
    ) -> ChatResult | Iterator[str]:
        if self.paused:
            raise RuntimeError("provider called while paused")
        self.payloads.append(
            {
                "messages": [message.content for message in messages],
                "images": list(images or []),
                "stream": stream,
            }
        )
        if stream:
            return self._stream()
        return ChatResult(text=self.reply, input_tokens=8, output_tokens=8)

    def transcribe(self, audio: bytes) -> str:
        if self.paused:
            raise RuntimeError("provider called while paused")
        self.payloads.append({"audio_bytes": len(audio)})
        return "scroll down"

    def _stream(self) -> Iterator[str]:
        yield from self.reply.splitlines(keepends=True)

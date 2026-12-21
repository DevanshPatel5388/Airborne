"""Provider interface. Every cloud client is a thin HTTP adapter."""

from __future__ import annotations

from collections.abc import Iterator
from dataclasses import dataclass, field
from typing import Protocol


@dataclass
class ChatMessage:
    """One chat turn."""

    role: str
    content: str


@dataclass
class ChatResult:
    """Completed or streamed chat output plus usage."""

    text: str
    input_tokens: int = 0
    output_tokens: int = 0
    chunks: list[str] = field(default_factory=list)


class Provider(Protocol):
    """Cloud model client."""

    name: str

    def chat(
        self,
        messages: list[ChatMessage],
        images: list[bytes] | None = None,
        stream: bool = False,
    ) -> ChatResult | Iterator[str]:
        """Send a chat request. Images are already privacy-filtered."""

    def transcribe(self, audio: bytes) -> str:
        """Transcribe audio. Used only when cloud speech is enabled."""

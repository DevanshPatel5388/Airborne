"""Second barrier: hide sensitive text on every outgoing model call."""

from __future__ import annotations

from collections.abc import AsyncIterator, Sequence
from typing import Any

from airborne.privacy.text import hide_text
from airborne.types import Frame, Message, ToolSpec


def hide_messages(messages: Sequence[Message]) -> list[Message]:
    return [Message(message.role, hide_text(message.content)) for message in messages]


class FilteredProvider:
    """Wrap a provider so stream() never sees raw sensitive text."""

    def __init__(self, inner: Any) -> None:
        self._inner = inner

    def __getattr__(self, name: str) -> Any:
        return getattr(self._inner, name)

    async def stream(
        self,
        messages: list[Message],
        *,
        images: Sequence[Frame] = (),
        tools: Sequence[ToolSpec] = (),
        max_tokens: int = 800,
    ) -> AsyncIterator[str]:
        async for chunk in self._inner.stream(
            hide_messages(messages),
            images=images,
            tools=tools,
            max_tokens=max_tokens,
        ):
            yield chunk


class FilteredDecider:
    """Wrap a decider so decide() never sees raw sensitive text."""

    def __init__(self, inner: Any) -> None:
        self._inner = inner

    def __getattr__(self, name: str) -> Any:
        return getattr(self._inner, name)

    async def decide(self, questions: list[Any], *, text: str = "", images: Sequence[Any] = (), state: dict | None = None) -> list[Any]:
        hidden_state = None
        if state is not None:
            hidden_state = {key: hide_text(value) if isinstance(value, str) else value for key, value in state.items()}
        return await self._inner.decide(questions, text=hide_text(text), images=images, state=hidden_state)

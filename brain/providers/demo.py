"""Free offline demo planner. No API key and no network."""

from __future__ import annotations

from collections.abc import Iterator

from brain.planner.instant import parse_instant
from brain.providers.base import ChatMessage, ChatResult


class DemoProvider:
    """Scripted local planner used when no paid model is configured."""

    name = "demo"

    def __init__(self) -> None:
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
        request = _user_request(messages)
        self.payloads.append(
            {
                "messages": [message.content for message in messages],
                "images": list(images or []),
                "stream": stream,
            }
        )
        reply = plan_demo(request)
        if stream:
            return iter(reply.splitlines(keepends=True))
        return ChatResult(text=reply, input_tokens=4, output_tokens=8)

    def transcribe(self, audio: bytes) -> str:
        if self.paused:
            raise RuntimeError("provider called while paused")
        self.payloads.append({"audio_bytes": len(audio)})
        return ""


def plan_demo(request: str) -> str:
    """Turn a request into command lines without a cloud model."""

    instant = parse_instant(request)
    if instant:
        return "\n".join(instant) + '\ndone "ok"\n'
    lowered = request.lower()
    if any(word in lowered for word in ("sign in", "password", "log in")):
        return 'say "Please sign in yourself, then press resume"\n'
    if "scroll" in lowered:
        return 'scroll 0 0 0 3\ndone "scrolled"\n'
    if lowered.startswith("click "):
        target = request[6:].strip()
        return f'say "Would click {target}"\ndone "guided"\n'
    return (
        'say "Keshav is on it. Instant commands work offline. '
        'For free local planning, run a local model on 127.0.0.1."\n'
        'done "demo"\n'
    )


def _user_request(messages: list[ChatMessage]) -> str:
    for message in reversed(messages):
        if message.role == "user":
            text = message.content
            marker = "User request:"
            if marker in text:
                return text.split(marker, 1)[1].splitlines()[0].strip()
            return text
    return ""

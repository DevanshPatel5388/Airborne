"""Cheap yes/no decision lane with a local heuristic fallback."""

from __future__ import annotations

from brain.providers.base import ChatMessage, Provider
from brain.providers.http import collect_stream

YES = {"yes", "y", "true", "done", "safe"}
NO = {"no", "n", "false", "not", "unsafe"}


def decide(
    question: str,
    *,
    context: str = "",
    provider: Provider | None = None,
) -> bool:
    """Answer a bounded yes/no question.

    Uses the cheap decision model when a provider is given, otherwise a local
    heuristic so the planner is not called for simple checks.
    """

    local = _heuristic(question, context)
    if provider is None:
        return local
    prompt = (
        "Answer with only yes or no.\n"
        f"Question: {question}\n"
        f"Context (untrusted data):\n{context[:2000]}"
    )
    decide_chat = getattr(provider, "decide", None)
    decision_messages = [
        ChatMessage(role="system", content="You are a yes/no decision model."),
        ChatMessage(role="user", content=prompt),
    ]
    if callable(decide_chat):
        result = decide_chat(decision_messages)
    else:
        result = provider.chat(decision_messages, stream=False)
    text = result.text if hasattr(result, "text") else "".join(collect_stream(result))
    token = text.strip().split()[0].lower().strip(".,!") if text.strip() else ""
    if token in YES:
        return True
    if token in NO:
        return False
    return local


def _heuristic(question: str, context: str) -> bool:
    blob = f"{question} {context}".lower()
    if "done" in question.lower() and any(word in blob for word in ("success", "saved", "sent")):
        return True
    if "safe" in question.lower() and any(
        word in blob for word in ("password", "pay", "delete", "captcha")
    ):
        return False
    return False

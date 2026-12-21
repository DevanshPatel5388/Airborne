"""Build the single selected provider client."""

from __future__ import annotations

from brain.net.egress import EgressGuard
from brain.providers.anthropic_client import AnthropicProvider
from brain.providers.base import Provider
from brain.providers.demo import DemoProvider
from brain.providers.gemini_client import GeminiProvider
from brain.providers.mock import MockProvider
from brain.providers.openai_client import OpenAICompatibleProvider

OPENAI_BASE = "https://api.openai.com/v1"
OPENROUTER_BASE = "https://openrouter.ai/api/v1"


def build_provider(
    *,
    name: str,
    guard: EgressGuard,
    api_key: str,
    model: str,
    base_url: str = "",
) -> Provider:
    """Return the client for the selected provider.

    Args:
        name: openai, anthropic, gemini, openrouter, openai-compatible, or mock.
        guard: Egress allowlist for this session.
        api_key: Key from the OS keychain. Ignored for mock.
        model: Planner or decision model id.
        base_url: Required for openai-compatible.
    """

    if name in {"mock", "demo"}:
        return DemoProvider() if name == "demo" else MockProvider()
    if name == "local":
        return OpenAICompatibleProvider(
            name="local",
            guard=guard,
            api_key=api_key or "local",
            model=model or "local",
            base_url=base_url or "http://127.0.0.1:11434/v1",
        )
    if name == "openai":
        return OpenAICompatibleProvider(
            name="openai",
            guard=guard,
            api_key=api_key,
            model=model,
            base_url=OPENAI_BASE,
        )
    if name == "openrouter":
        return OpenAICompatibleProvider(
            name="openrouter",
            guard=guard,
            api_key=api_key,
            model=model,
            base_url=OPENROUTER_BASE,
        )
    if name == "openai-compatible":
        if not base_url:
            raise ValueError("openai-compatible requires a base URL")
        return OpenAICompatibleProvider(
            name="openai-compatible",
            guard=guard,
            api_key=api_key,
            model=model,
            base_url=base_url,
        )
    if name == "anthropic":
        return AnthropicProvider(guard=guard, api_key=api_key, model=model)
    if name == "gemini":
        return GeminiProvider(guard=guard, api_key=api_key, model=model)
    raise ValueError(f"Unknown provider {name!r}")

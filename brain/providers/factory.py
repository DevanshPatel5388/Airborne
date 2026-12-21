"""Build the single selected provider client."""

from __future__ import annotations

from brain.net.egress import EgressGuard
from brain.providers.base import Provider
from brain.providers.cloudflare_client import CloudflareProvider
from brain.providers.demo import DemoProvider
from brain.providers.gemini_client import GeminiProvider
from brain.providers.mock import MockProvider
from brain.providers.openai_client import OpenAICompatibleProvider

OPENROUTER_BASE = "https://openrouter.ai/api/v1"
GROQ_BASE = "https://api.groq.com/openai/v1"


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
    if name in {"openai", "anthropic", "local", "openai-compatible"}:
        raise ValueError(f"{name} is not a free provider")
    if name == "groq":
        return OpenAICompatibleProvider(
            name="groq",
            guard=guard,
            api_key=api_key,
            model=model,
            base_url=GROQ_BASE,
        )
    if name == "openrouter":
        return OpenAICompatibleProvider(
            name="openrouter",
            guard=guard,
            api_key=api_key,
            model=model,
            base_url=OPENROUTER_BASE,
        )
    if name == "gemini":
        return GeminiProvider(guard=guard, api_key=api_key, model=model)
    if name == "cloudflare":
        return CloudflareProvider(
            guard=guard,
            api_key=api_key,
            model=model,
            account_id=base_url,
        )
    raise ValueError(f"Unknown provider {name!r}")

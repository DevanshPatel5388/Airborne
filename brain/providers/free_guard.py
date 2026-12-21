"""Refuse any model or provider response that could create a bill."""

from __future__ import annotations

FREE_MODELS: dict[str, frozenset[str]] = {
    "gemini": frozenset(
        {
            "gemini-2.5-flash",
            "gemini-2.5-flash-lite",
            "gemini-3.5-flash-lite",
            "gemini-3.1-flash-lite",
            "gemini-3.6-flash",
            "gemini-3.8-flash",
        }
    ),
    "groq": frozenset(
        {
            "openai/gpt-oss-20b",
            "openai/gpt-oss-120b",
            "qwen/qwen3.8-27b",
            "whisper-large-v3",
            "whisper-large-v3-turbo",
        }
    ),
    "openrouter": frozenset(
        {
            "nvidia/nemotron-3.5-super-vl:free",
            "nvidia/nemotron-3-nano-omni-30b-a3b-reasoning:free",
            "google/gemma-4-31b-it:free",
            "google/gemma-4-26b-a4b-it:free",
            "meta-llama/llama-3.2-3b-instruct:free",
            "qwen/qwen3-8b:free",
        }
    ),
    "cloudflare": frozenset(
        {
            "@cf/meta/llama-3.2-11b-vision-instruct",
            "@cf/meta/llama-4-scout-17b-16e-instruct",
            "@cf/openai/gpt-oss-20b",
            "@cf/meta/llama-3.3-70b-instruct-fp8-fast",
        }
    ),
}

VISION_MODELS: dict[str, frozenset[str]] = {
    "gemini": frozenset(
        {
            "gemini-2.5-flash",
            "gemini-2.5-flash-lite",
            "gemini-3.5-flash-lite",
            "gemini-3.1-flash-lite",
            "gemini-3.6-flash",
            "gemini-3.8-flash",
        }
    ),
    "groq": frozenset(),
    "openrouter": frozenset(
        {
            "nvidia/nemotron-3.5-super-vl:free",
            "nvidia/nemotron-3-nano-omni-30b-a3b-reasoning:free",
            "google/gemma-4-31b-it:free",
            "google/gemma-4-26b-a4b-it:free",
        }
    ),
    "cloudflare": frozenset(
        {
            "@cf/meta/llama-3.2-11b-vision-instruct",
            "@cf/meta/llama-4-scout-17b-16e-instruct",
        }
    ),
}

PLANNER_RANK: dict[str, tuple[str, ...]] = {
    "openrouter": (
        "nvidia/nemotron-3.5-super-vl:free",
        "google/gemma-4-31b-it:free",
        "nvidia/nemotron-3-nano-omni-30b-a3b-reasoning:free",
        "google/gemma-4-26b-a4b-it:free",
    ),
    "gemini": (
        "gemini-3.8-flash",
        "gemini-3.6-flash",
        "gemini-2.5-flash",
        "gemini-2.5-flash-lite",
    ),
    "cloudflare": (
        "@cf/meta/llama-4-scout-17b-16e-instruct",
        "@cf/meta/llama-3.2-11b-vision-instruct",
    ),
}


def model_has_vision(provider: str, model: str, *, flagged: bool | None = None) -> bool:
    """Return True when this model may receive screenshots."""

    if flagged is not None:
        return flagged
    return model.strip() in VISION_MODELS.get(provider, frozenset())


BILLING_MARKERS = (
    "billing",
    "payment required",
    "payment_required",
    "insufficient credits",
    "credit balance",
    "credits",
    "paid plan",
)


class FreeModelDenied(ValueError):
    """Raised when a model is not on the free allowlist."""


class BillingDenied(RuntimeError):
    """Raised when a provider asks for payment. The provider is then disabled."""


def assert_free_model(provider: str, model: str, *, extra: frozenset[str] | None = None) -> str:
    """Return ``model`` if it is free for ``provider``.

    Args:
        provider: gemini, groq, openrouter, or cloudflare.
        model: Model id from config.
        extra: Additional ids learned by ``airborne models --refresh``.
    """

    cleaned = model.strip()
    if provider == "openrouter" and not cleaned.endswith(":free"):
        raise FreeModelDenied(f"OpenRouter model {cleaned!r} is not a :free model")
    allowed = set(FREE_MODELS.get(provider, frozenset()))
    if extra:
        allowed.update(extra)
    if cleaned not in allowed:
        raise FreeModelDenied(f"{provider} model {cleaned!r} is not on the free allowlist")
    return cleaned


def billing_error(status: int, body: str) -> bool:
    """Return True if the response is a billing, credits, or payment error."""

    if status == 402:
        return True
    lowered = body.lower()
    return any(marker in lowered for marker in BILLING_MARKERS)


def quota_error(status: int, body: str) -> bool:
    """Return True if the response is a rate-limit or free-quota error."""

    if status == 429:
        return True
    lowered = body.lower()
    return "quota" in lowered or "rate limit" in lowered or "daily free allocation" in lowered

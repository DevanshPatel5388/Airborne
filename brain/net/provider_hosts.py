"""Canonical API hosts for the single provider the user selects.

These hostnames are the only non-loopback destinations Airborne may contact.
They are listed here so the egress allowlist and the hard-coded URL scan share
one source of truth.
"""

from __future__ import annotations

from urllib.parse import urlparse

# Host only. Paths are chosen by the provider client in a later milestone.
PROVIDER_HOSTS: dict[str, str] = {
    "openai": "api.openai.com",
    "anthropic": "api.anthropic.com",
    "gemini": "generativelanguage.googleapis.com",
    "openrouter": "openrouter.ai",
}

LOOPBACK_HOSTS = frozenset({"127.0.0.1", "::1", "localhost"})


def normalize_host(host: str | None) -> str:
    """Return a lowercase hostname with a trailing dot removed."""

    if not host:
        return ""
    cleaned = host.strip().lower().rstrip(".")
    if cleaned.startswith("[") and cleaned.endswith("]"):
        cleaned = cleaned[1:-1]
    return cleaned


def host_from_base_url(base_url: str) -> str:
    """Extract the hostname from an OpenAI-compatible base URL.

    Args:
        base_url: Absolute http or https URL.

    Returns:
        Normalized hostname.

    Raises:
        ValueError: If the URL has no host or uses a non-HTTP scheme.
    """

    parsed = urlparse(base_url)
    if parsed.scheme not in {"http", "https"}:
        raise ValueError("openai-compatible base_url must start with http:// or https://")
    host = normalize_host(parsed.hostname)
    if not host:
        raise ValueError("openai-compatible base_url must include a hostname")
    return host


def resolve_provider_host(provider_name: str, base_url: str = "") -> str | None:
    """Return the single extra host allowed for the selected provider.

    Args:
        provider_name: Value of config provider.name. Empty means none selected.
        base_url: Required when provider_name is openai-compatible.

    Returns:
        Hostname, or None when no provider is selected.

    Raises:
        ValueError: If the provider is unknown or the compatible URL is invalid.
    """

    name = provider_name.strip()
    if not name or name in {"demo", "local"}:
        return None
    if name == "openai-compatible":
        if not base_url:
            raise ValueError("openai-compatible requires provider.base_url in config.toml")
        return host_from_base_url(base_url)
    try:
        return PROVIDER_HOSTS[name]
    except KeyError as exc:
        raise ValueError(f"Unknown provider {name!r}") from exc

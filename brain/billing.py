"""Store and read free-plan billing confirmations. Keys never live here."""

from __future__ import annotations

import json
from pathlib import Path

from brain.paths import data_dir

WARNINGS = {
    "gemini": (
        "A Google AI Studio key from a Google Cloud project with billing enabled "
        "is charged. Confirm this key comes from a project without billing."
    ),
    "groq": (
        "Adding a card upgrades a Groq account to a paid tier. "
        "Confirm this account is still on the free plan."
    ),
    "openrouter": (
        "OpenRouter :free models have daily limits. Buying credits is never needed."
    ),
    "cloudflare": (
        "A Cloudflare Workers Paid plan bills overage above the free neuron allowance. "
        "Confirm this account is on the free plan."
    ),
}


def confirmation_path(path: Path | None = None) -> Path:
    """Return the local billing-free confirmation file."""

    return path or (data_dir() / "billing-free.json")


def load_confirmations(path: Path | None = None) -> dict[str, bool]:
    """Return stored free-plan confirmations."""

    target = confirmation_path(path)
    if not target.exists():
        return {}
    try:
        raw = json.loads(target.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    if not isinstance(raw, dict):
        return {}
    return {str(name): bool(value) for name, value in raw.items()}


def confirm_free(provider: str, path: Path | None = None) -> None:
    """Record that the user confirmed this provider is on a free plan."""

    data = load_confirmations(path)
    data[provider] = True
    confirmation_path(path).write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def is_confirmed(provider: str, path: Path | None = None) -> bool:
    """Return True when the user confirmed this provider stays free."""

    return bool(load_confirmations(path).get(provider))

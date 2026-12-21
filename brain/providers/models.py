"""Read-only listing of currently free models. Uses the egress allowlist."""

from __future__ import annotations

import json
from pathlib import Path

from brain.net.egress import EgressGuard
from brain.paths import data_dir
from brain.providers.free_guard import FREE_MODELS


def refresh_free_models(
    guard: EgressGuard,
    *,
    keys: dict[str, str],
    account_id: str = "",
    cache_path: Path | None = None,
) -> dict[str, list[str]]:
    """List free models for each enabled provider and cache the ids.

    Args:
        guard: Allowlist that already includes the enabled provider hosts.
        keys: Provider keys from the keychain.
        account_id: Cloudflare account id, required only for that provider.
        cache_path: Optional cache file.
    """

    found: dict[str, list[str]] = {}
    if "gemini" in keys:
        found["gemini"] = _gemini_models(guard, keys["gemini"])
    if "groq" in keys:
        found["groq"] = _openai_models(guard, "https://api.groq.com/openai/v1/models", keys["groq"])
    if "openrouter" in keys:
        models = _openai_models(guard, "https://openrouter.ai/api/v1/models", keys["openrouter"])
        found["openrouter"] = [item for item in models if item.endswith(":free")]
    if "cloudflare" in keys and account_id:
        found["cloudflare"] = _cloudflare_models(guard, keys["cloudflare"], account_id)
    path = cache_path or (data_dir() / "free-models.json")
    path.write_text(json.dumps(found), encoding="utf-8")
    return found


def cached_free_models(path: Path | None = None) -> dict[str, frozenset[str]]:
    """Return cached free model ids, or an empty map."""

    cache = path or (data_dir() / "free-models.json")
    if not cache.exists():
        return {}
    try:
        raw = json.loads(cache.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    if not isinstance(raw, dict):
        return {}
    return {
        str(name): frozenset(str(item) for item in models)
        for name, models in raw.items()
        if isinstance(models, list)
    }


def _gemini_models(guard: EgressGuard, key: str) -> list[str]:
    url = "https://generativelanguage.googleapis.com/v1beta/models"
    response = guard.get(url, headers={"x-goog-api-key": key})
    response.raise_for_status()
    data = response.json()
    names: list[str] = []
    for item in data.get("models") or []:
        raw = str(item.get("name") or "")
        model = raw.split("/")[-1]
        methods = item.get("supportedGenerationMethods") or []
        if "generateContent" in methods and model in FREE_MODELS["gemini"]:
            names.append(model)
    return names


def _openai_models(guard: EgressGuard, url: str, key: str) -> list[str]:
    response = guard.get(url, headers={"Authorization": f"Bearer {key}"})
    response.raise_for_status()
    data = response.json()
    names: list[str] = []
    for item in data.get("data") or []:
        model = str(item.get("id") or "")
        if model:
            names.append(model)
    return names


def _cloudflare_models(guard: EgressGuard, key: str, account_id: str) -> list[str]:
    url = f"https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/models/search"
    response = guard.get(url, headers={"Authorization": f"Bearer {key}"})
    response.raise_for_status()
    data = response.json()
    names: list[str] = []
    for item in data.get("result") or []:
        model = str(item.get("name") or item.get("id") or "")
        if model in FREE_MODELS["cloudflare"]:
            names.append(model)
    return names

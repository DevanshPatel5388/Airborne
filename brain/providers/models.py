"""Read-only listing of currently free models. Uses the egress allowlist."""

from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path

from brain.config import AirborneConfig
from brain.net.egress import EgressGuard
from brain.paths import data_dir
from brain.providers.free_guard import FREE_MODELS, PLANNER_RANK, model_has_vision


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


@dataclass(frozen=True)
class ModelReview:
    """Stale configured models and suggested free replacements."""

    lines: tuple[str, ...]
    replacements: dict[str, str]


def review_configured_models(
    config: AirborneConfig,
    found: dict[str, list[str]],
) -> ModelReview:
    """Flag configured models that are missing or no longer free."""

    configured = {
        "gemini": config.gemini_model,
        "groq": config.groq_model,
        "openrouter": config.openrouter_planner,
        "cloudflare": config.cloudflare_planner,
    }
    lines: list[str] = []
    replacements: dict[str, str] = {}
    for provider, model in configured.items():
        if provider not in found:
            continue
        live = set(found[provider])
        free = model in live and (
            provider != "openrouter" or model.endswith(":free")
        )
        if free and (provider == "groq" or model_has_vision(provider, model)):
            lines.append(f"{provider} planner {model}: ok")
            continue
        suggestion = _suggest(provider, live)
        lines.append(f"STALE {provider} model {model}")
        if suggestion:
            lines.append(f"suggested {provider} replacement: {suggestion}")
            replacements[provider] = suggestion
        else:
            lines.append(f"no free replacement found for {provider}")
    decision = config.openrouter_decision
    if "openrouter" in found and decision not in set(found["openrouter"]):
        lines.append(f"STALE openrouter decision model {decision}")
    return ModelReview(tuple(lines), replacements)


def apply_model_replacements(replacements: dict[str, str], path: Path | None = None) -> Path:
    """Write confirmed planner replacements to the local config."""

    from brain.paths import data_dir
    from brain.wizard import _replace_section_value

    target = path or (data_dir() / "config.toml")
    text = target.read_text(encoding="utf-8") if target.exists() else ""
    if not text:
        from brain.config import DEFAULT_CONFIG_PATH

        text = DEFAULT_CONFIG_PATH.read_text(encoding="utf-8")
    keys = {
        "gemini": "gemini_model",
        "groq": "groq_model",
        "openrouter": "openrouter_planner",
        "cloudflare": "cloudflare_planner",
    }
    for provider, model in replacements.items():
        text = _replace_section_value(text, "free", keys[provider], model)
    target.write_text(text, encoding="utf-8")
    return target


def _suggest(provider: str, live: set[str]) -> str:
    for model in PLANNER_RANK.get(provider, ()):
        if model in live and model_has_vision(provider, model):
            return model
    vision = [item for item in sorted(live) if model_has_vision(provider, item)]
    return vision[0] if vision else ""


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

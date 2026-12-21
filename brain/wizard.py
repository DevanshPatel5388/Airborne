"""First-run setup: pick one provider, store the key in the OS keychain."""

from __future__ import annotations

import getpass
from pathlib import Path

from brain.config import ALLOWED_PROVIDERS, DEFAULT_CONFIG_PATH
from brain.keystore import KeyStore, default_keystore
from brain.paths import data_dir

PROVIDER_CHOICES = tuple(sorted(name for name in ALLOWED_PROVIDERS if name))


def write_local_config(
    *,
    provider: str,
    planner_model: str,
    decision_model: str,
    base_url: str = "",
    path: Path | None = None,
) -> Path:
    """Write provider and model names to the local config. Never writes the key."""

    if provider not in PROVIDER_CHOICES:
        raise ValueError(f"Choose one provider: {', '.join(PROVIDER_CHOICES)}")
    target = path or (data_dir() / "config.toml")
    text = DEFAULT_CONFIG_PATH.read_text(encoding="utf-8")
    text = _replace_provider_value(text, "name", provider)
    text = _replace_provider_value(text, "planner_model", planner_model)
    text = _replace_provider_value(text, "decision_model", decision_model)
    text = _replace_provider_value(text, "base_url", base_url)
    target.write_text(text, encoding="utf-8")
    return target


def run_wizard(
    *,
    provider: str | None = None,
    planner_model: str | None = None,
    decision_model: str | None = None,
    base_url: str = "",
    api_key: str | None = None,
    keystore: KeyStore | None = None,
    interactive: bool = True,
) -> Path:
    """Run first-run setup.

    The API key is read with getpass when not supplied, then stored in the
    keychain. It is never printed.
    """

    store = keystore or default_keystore()
    if interactive and not provider:
        print("Pick one provider:", ", ".join(PROVIDER_CHOICES))
        provider = input("Provider: ").strip()
    if interactive and not planner_model:
        planner_model = input("Planner model: ").strip()
    if interactive and not decision_model:
        decision_model = input("Decision model (cheaper): ").strip()
    if provider == "openai-compatible" and interactive and not base_url:
        base_url = input("OpenAI-compatible base URL: ").strip()
    if not provider or not planner_model or not decision_model:
        raise ValueError("provider, planner model, and decision model are required")
    if provider in {"demo", "local"}:
        api_key = api_key or ""
    elif api_key is None and interactive:
        api_key = getpass.getpass("API key (hidden, stored in the OS keychain): ")
    if provider not in {"demo", "local"} and not api_key:
        raise ValueError("API key is required")
    if api_key:
        store.set(api_key)
    return write_local_config(
        provider=provider,
        planner_model=planner_model,
        decision_model=decision_model,
        base_url=base_url,
    )


def _replace_provider_value(text: str, key: str, value: str) -> str:
    lines = []
    in_provider = False
    replaced = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_provider = stripped == "[provider]"
        if in_provider and (stripped.startswith(f"{key} ") or stripped.startswith(f"{key}=")):
            lines.append(f'{key} = "{value}"')
            replaced = True
        else:
            lines.append(line)
    if not replaced:
        lines.append(f'{key} = "{value}"')
    return "\n".join(lines) + "\n"

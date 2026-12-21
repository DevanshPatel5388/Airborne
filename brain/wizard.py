"""First-run setup for free providers. Keys stay in the OS keychain."""

from __future__ import annotations

import getpass
import webbrowser
from collections.abc import Callable
from pathlib import Path

from brain.billing import WARNINGS, confirm_free
from brain.config import DEFAULT_CONFIG_PATH, FREE_PROVIDERS
from brain.keystore import KeyStore, default_keystore
from brain.net.egress import guard_from_config
from brain.paths import data_dir
from brain.providers.base import ChatMessage
from brain.providers.factory import build_provider
from brain.runtime import load_runtime_config

SIGNUP = {
    "gemini": "https://aistudio.google.com/apikey",
    "groq": "https://console.groq.com/keys",
    "openrouter": "https://openrouter.ai/keys",
    "cloudflare": "https://dash.cloudflare.com/",
}
NOTICE = {
    "gemini": "Google free-tier prompts may be used to improve their models.",
    "groq": "Groq free-tier prompts may be retained under their free-plan terms.",
    "openrouter": "OpenRouter free models may log prompts under the provider terms.",
    "cloudflare": "Cloudflare free Workers AI requests count against the daily neuron allowance.",
}


def write_local_config(
    *,
    provider: str = "demo",
    planner_model: str = "",
    decision_model: str = "",
    base_url: str = "",
    enabled: list[str] | None = None,
    path: Path | None = None,
) -> Path:
    """Write free-provider settings to the local config. Never writes a key."""

    target = path or (data_dir() / "config.toml")
    text = DEFAULT_CONFIG_PATH.read_text(encoding="utf-8")
    chosen = enabled or []
    text = _replace_section_value(text, "provider", "name", provider if chosen else "demo")
    text = _replace_section_value(text, "provider", "planner_model", planner_model)
    text = _replace_section_value(text, "provider", "decision_model", decision_model)
    rendered = ", ".join(f'"{item}"' for item in chosen)
    text = _replace_free_enabled(text, rendered)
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
    probe: Callable[[str, str], None] | None = None,
    open_browser: Callable[[str], None] | None = None,
    confirm_free_plan: bool = False,
) -> Path:
    """Walk through each free provider. Any provider may be skipped.

    The API key is read with getpass, stored in the keychain, and never printed.
    """

    store = keystore or default_keystore()
    if provider and api_key:
        if provider not in FREE_PROVIDERS:
            raise ValueError(f"{provider} is not a free provider")
        print(WARNINGS[provider])
        if not confirm_free_plan:
            raise ValueError(f"confirm {provider} is on the free plan before saving the key")
        confirm_free(provider)
        store.set_named(provider, api_key)
        store.set(api_key)
        if probe:
            probe(provider, api_key)
        return write_local_config(provider="router", enabled=[provider])

    enabled: list[str] = []
    opener = open_browser or webbrowser.open
    for name in FREE_PROVIDERS:
        print(NOTICE[name])
        print(WARNINGS[name])
        if interactive:
            answer = input(f"Set up {name}? [y/N/skip] ").strip().lower()
            if answer not in {"y", "yes"}:
                continue
            confirmed = input(f"Confirm {name} is on the free plan? [y/N] ").strip().lower()
            if confirmed not in {"y", "yes"}:
                print(f"Skipped {name}: free-plan confirmation is required.")
                continue
            confirm_free(name)
            print(f"Sign up: {SIGNUP[name]}")
            opener(SIGNUP[name])
            key = getpass.getpass(f"{name} API key (hidden): ").strip()
        else:
            key = ""
        if not key:
            continue
        store.set_named(name, key)
        checker = probe or _probe
        checker(name, key)
        enabled.append(name)
        print(f"{name} key works.")
    if not enabled:
        return write_local_config(provider="demo", enabled=[])
    return write_local_config(provider="router", enabled=enabled)


def _probe(provider: str, key: str) -> None:
    config = load_runtime_config()
    guard = guard_from_config(config)
    try:
        model = {
            "gemini": config.gemini_model,
            "groq": config.groq_model,
            "openrouter": config.openrouter_decision,
            "cloudflare": config.cloudflare_decision,
        }[provider]
        client = build_provider(
            name=provider,
            guard=guard,
            api_key=key,
            model=model,
            base_url=config.cloudflare_account_id,
        )
        client.chat([ChatMessage(role="user", content="Reply with the word ok.")])
    finally:
        guard.close()


def _replace_section_value(text: str, section: str, key: str, value: str) -> str:
    lines = []
    in_section = False
    replaced = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_section = stripped == f"[{section}]"
        if in_section and (stripped.startswith(f"{key} ") or stripped.startswith(f"{key}=")):
            lines.append(f'{key} = "{value}"')
            replaced = True
        else:
            lines.append(line)
    if not replaced:
        lines.append(f'{key} = "{value}"')
    return "\n".join(lines) + "\n"


def _replace_free_enabled(text: str, rendered: str) -> str:
    lines = []
    in_free = False
    replaced = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_free = stripped == "[free]"
        if in_free and stripped.startswith("enabled"):
            lines.append(f"enabled = [{rendered}]")
            replaced = True
        else:
            lines.append(line)
    if not replaced:
        lines.extend(["", "[free]", f"enabled = [{rendered}]"])
    return "\n".join(lines) + "\n"

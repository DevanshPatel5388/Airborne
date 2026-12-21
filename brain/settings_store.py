"""Read and write the user config.toml in the Airborne data folder."""

from __future__ import annotations

from pathlib import Path

from brain.config import DEFAULT_CONFIG_PATH, load_config
from brain.paths import data_dir

EDITABLE = {
    "provider.name",
    "provider.planner_model",
    "provider.decision_model",
    "free.enabled",
    "free.gemini_model",
    "free.groq_model",
    "free.openrouter_planner",
    "free.openrouter_decision",
    "free.cloudflare_planner",
    "free.cloudflare_decision",
    "free.cloudflare_account_id",
    "budget.max_requests_per_task",
    "capture.max_edge_px",
    "capture.jpeg_quality",
    "capture.max_fps",
    "hotkeys.push_to_talk",
    "hotkeys.pause",
    "hotkeys.private_mode",
    "privacy.redact_contact_info",
    "speech.cloud_speech",
    "privacy.auto_pause",
    "speech.live_talk",
    "mode.default",
    "theme.follow_os",
    "theme.companion_name",
}


def user_config_path() -> Path:
    """Return %APPDATA%\\Airborne\\config.toml or the local equivalent."""

    return data_dir() / "config.toml"


def ensure_user_config() -> Path:
    """Copy the packaged defaults into the data folder on first run."""

    path = user_config_path()
    if not path.exists():
        path.write_text(DEFAULT_CONFIG_PATH.read_text(encoding="utf-8"), encoding="utf-8")
    return path


def read_user_values() -> dict[str, str]:
    """Return editable settings as strings for the settings window."""

    path = ensure_user_config()
    config = load_config(path)
    return {
        "provider.name": config.provider.name or "demo",
        "provider.planner_model": config.provider.planner_model,
        "provider.decision_model": config.provider.decision_model,
        "free.enabled": ",".join(config.free_providers),
        "free.gemini_model": config.gemini_model,
        "free.groq_model": config.groq_model,
        "free.openrouter_planner": config.openrouter_planner,
        "free.openrouter_decision": config.openrouter_decision,
        "free.cloudflare_planner": config.cloudflare_planner,
        "free.cloudflare_decision": config.cloudflare_decision,
        "free.cloudflare_account_id": config.cloudflare_account_id,
        "budget.max_requests_per_task": str(config.max_requests_per_task),
        "capture.max_edge_px": str(config.max_edge_px),
        "capture.jpeg_quality": str(config.jpeg_quality),
        "capture.max_fps": str(config.max_fps),
        "hotkeys.push_to_talk": config.push_to_talk,
        "hotkeys.pause": config.pause_hotkey,
        "hotkeys.private_mode": config.private_hotkey,
        "privacy.redact_contact_info": str(config.redact_contact_info).lower(),
        "speech.cloud_speech": str(config.cloud_speech).lower(),
        "privacy.auto_pause": "true",
        "speech.live_talk": "false",
        "mode.default": config.default_mode,
        "theme.follow_os": "true",
        "theme.companion_name": config.companion_name,
    }


def save_user_values(values: dict[str, str]) -> Path:
    """Validate and write editable settings to the user config.toml."""

    path = ensure_user_config()
    text = path.read_text(encoding="utf-8")
    for key, value in values.items():
        if key not in EDITABLE:
            raise ValueError(f"unknown setting {key}")
        section, name = key.split(".", 1)
        text = _replace_key(text, section, name, value)
    path.write_text(text, encoding="utf-8")
    load_config(path)
    return path


def _replace_key(text: str, section: str, name: str, value: str) -> str:
    lines = text.splitlines()
    current = ""
    rendered = _render(value)
    for index, line in enumerate(lines):
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            current = stripped[1:-1]
            continue
        if current == section and stripped.startswith(f"{name} "):
            lines[index] = f"{name} = {rendered}"
            return "\n".join(lines) + "\n"
    raise ValueError(f"setting {section}.{name} is missing from config.toml")


def _render(value: str) -> str:
    lowered = value.strip().lower()
    if lowered in {"true", "false"}:
        return lowered
    if value.strip().isdigit():
        return value.strip()
    if "," in value and not value.strip().startswith("["):
        items = [item.strip() for item in value.split(",") if item.strip()]
        inner = ", ".join(f'"{item}"' for item in items)
        return f"[{inner}]"
    if value.strip().startswith("["):
        return value.strip()
    try:
        float(value)
        if "." in value:
            return value.strip()
    except ValueError:
        pass
    return f'"{value}"'

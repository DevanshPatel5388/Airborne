"""Load Airborne configuration from TOML. API keys are never read from this file."""

from __future__ import annotations

import tomllib
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CONFIG_PATH = REPO_ROOT / "config.toml"

ALLOWED_PROVIDERS = frozenset(
    {
        "",
        "demo",
        "local",
        "openai",
        "anthropic",
        "gemini",
        "openrouter",
        "openai-compatible",
    }
)


@dataclass(frozen=True)
class ProviderConfig:
    """Selected cloud provider and model names. Keys live in the OS keychain."""

    name: str
    planner_model: str
    decision_model: str
    base_url: str


@dataclass(frozen=True)
class AirborneConfig:
    """Parsed contents of config.toml."""

    provider: ProviderConfig
    per_task_usd: float
    max_edge_px: int
    jpeg_quality: int
    max_fps: float
    push_to_talk: str
    pause_hotkey: str
    default_mode: str
    companion_name: str
    redact_contact_info: bool = True


def load_config(path: Path | None = None) -> AirborneConfig:
    """Read and validate config.toml.

    Args:
        path: Optional override. Defaults to the repository config.toml.

    Returns:
        A frozen config object.

    Raises:
        ValueError: If the provider name is not one of the allowed values.
        FileNotFoundError: If the config file is missing.
    """

    config_path = path or DEFAULT_CONFIG_PATH
    with config_path.open("rb") as handle:
        raw = tomllib.load(handle)

    provider_raw = raw.get("provider", {})
    name = str(provider_raw.get("name", "")).strip()
    if name not in ALLOWED_PROVIDERS:
        allowed = ", ".join(sorted(p for p in ALLOWED_PROVIDERS if p))
        raise ValueError(f"Unknown provider {name!r}. Choose one of: {allowed}.")

    budget = raw.get("budget", {})
    capture = raw.get("capture", {})
    hotkeys = raw.get("hotkeys", {})
    mode = raw.get("mode", {})
    theme = raw.get("theme", {})
    privacy = raw.get("privacy", {})

    return AirborneConfig(
        provider=ProviderConfig(
            name=name,
            planner_model=str(provider_raw.get("planner_model", "")).strip(),
            decision_model=str(provider_raw.get("decision_model", "")).strip(),
            base_url=str(provider_raw.get("base_url", "")).strip(),
        ),
        per_task_usd=float(budget.get("per_task_usd", 0.50)),
        max_edge_px=int(capture.get("max_edge_px", 1024)),
        jpeg_quality=int(capture.get("jpeg_quality", 70)),
        max_fps=float(capture.get("max_fps", 2)),
        push_to_talk=str(hotkeys.get("push_to_talk", "ctrl+space")),
        pause_hotkey=str(hotkeys.get("pause", "ctrl+alt+p")),
        default_mode=str(mode.get("default", "dry-run")),
        companion_name=str(theme.get("companion_name", "Keshav")),
        redact_contact_info=bool(privacy.get("redact_contact_info", True)),
    )

"""Load Airborne configuration from TOML. API keys are never read from this file."""

from __future__ import annotations

import tomllib
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CONFIG_PATH = REPO_ROOT / "config.toml"

ALLOWED_PROVIDERS = frozenset({"", "demo", "gemini", "groq", "openrouter", "cloudflare", "router"})
FREE_PROVIDERS = ("gemini", "groq", "openrouter", "cloudflare")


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
    max_requests_per_task: int
    max_edge_px: int
    jpeg_quality: int
    max_fps: float
    push_to_talk: str
    pause_hotkey: str
    default_mode: str
    companion_name: str
    redact_contact_info: bool = True
    free_providers: tuple[str, ...] = ()
    gemini_model: str = "gemini-2.5-flash"
    groq_model: str = "openai/gpt-oss-20b"
    openrouter_planner: str = "nvidia/nemotron-3.5-super-vl:free"
    openrouter_decision: str = "meta-llama/llama-3.2-3b-instruct:free"
    cloudflare_planner: str = "@cf/meta/llama-4-scout-17b-16e-instruct"
    cloudflare_decision: str = "@cf/openai/gpt-oss-20b"
    cloudflare_account_id: str = ""
    quota_limits: dict[str, tuple[int, int]] | None = None
    cloud_speech: bool = False
    gemini_vision: bool = True
    groq_vision: bool = False
    openrouter_planner_vision: bool = True
    openrouter_decision_vision: bool = False
    cloudflare_planner_vision: bool = True
    cloudflare_decision_vision: bool = False
    private_hotkey: str = "ctrl+alt+m"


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
    speech = raw.get("speech", {})
    free = raw.get("free", {})
    enabled = tuple(str(item).strip() for item in free.get("enabled", []) if str(item).strip())
    for item in enabled:
        if item not in FREE_PROVIDERS:
            raise ValueError(f"Unknown free provider {item!r}")
    openrouter_planner = str(
        free.get("openrouter_planner", "nvidia/nemotron-3.5-super-vl:free")
    ).strip()
    openrouter_decision = str(
        free.get("openrouter_decision", "meta-llama/llama-3.2-3b-instruct:free")
    ).strip()
    for model in (openrouter_planner, openrouter_decision):
        if model and not model.endswith(":free"):
            raise ValueError(f"OpenRouter model {model!r} is not a :free model")
    limits: dict[str, tuple[int, int]] = {}
    raw_limits = free.get("limits", {})
    if isinstance(raw_limits, dict):
        for key, value in raw_limits.items():
            if isinstance(value, list) and len(value) == 2:
                limits[str(key)] = (int(value[0]), int(value[1]))

    return AirborneConfig(
        provider=ProviderConfig(
            name=name,
            planner_model=str(provider_raw.get("planner_model", "")).strip(),
            decision_model=str(provider_raw.get("decision_model", "")).strip(),
            base_url=str(provider_raw.get("base_url", "")).strip(),
        ),
        max_requests_per_task=int(budget.get("max_requests_per_task", 30)),
        max_edge_px=int(capture.get("max_edge_px", 768)),
        jpeg_quality=int(capture.get("jpeg_quality", 70)),
        max_fps=float(capture.get("max_fps", 2)),
        push_to_talk=str(hotkeys.get("push_to_talk", "ctrl+space")),
        pause_hotkey=str(hotkeys.get("pause", "ctrl+alt+p")),
        private_hotkey=str(hotkeys.get("private_mode", "ctrl+alt+m")),
        default_mode=str(mode.get("default", "dry-run")),
        companion_name=str(theme.get("companion_name", "Keshav")),
        redact_contact_info=bool(privacy.get("redact_contact_info", True)),
        free_providers=enabled,
        gemini_model=str(free.get("gemini_model", "gemini-2.5-flash")).strip(),
        groq_model=str(free.get("groq_model", "openai/gpt-oss-20b")).strip(),
        openrouter_planner=openrouter_planner,
        openrouter_decision=openrouter_decision,
        cloudflare_planner=str(
            free.get("cloudflare_planner", "@cf/meta/llama-4-scout-17b-16e-instruct")
        ).strip(),
        cloudflare_decision=str(free.get("cloudflare_decision", "@cf/openai/gpt-oss-20b")).strip(),
        cloudflare_account_id=str(free.get("cloudflare_account_id", "")).strip(),
        quota_limits=limits or None,
        cloud_speech=bool(speech.get("cloud_speech", False)),
        gemini_vision=bool(free.get("gemini_vision", True)),
        groq_vision=bool(free.get("groq_vision", False)),
        openrouter_planner_vision=bool(free.get("openrouter_planner_vision", True)),
        openrouter_decision_vision=bool(free.get("openrouter_decision_vision", False)),
        cloudflare_planner_vision=bool(free.get("cloudflare_planner_vision", True)),
        cloudflare_decision_vision=bool(free.get("cloudflare_decision_vision", False)),
    )

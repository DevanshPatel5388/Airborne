"""Paid models are refused while `free_only` is on (the default).

Allowed: the demo planner, offline checks, model servers on this computer,
Gemini, and OpenRouter models whose name ends in ":free". Airborne cannot see
whether a Google project has billing turned on: `NOTE` says so at startup.
"""

from __future__ import annotations

from ..config import Config, ConfigError, split_spec
from ..safety.egress import is_local, stt_is_local

DEFAULT_ON = True  # what `free_only` is when the user did not set it
# Free of charge on the free tier: https://ai.google.dev/gemini-api/docs/pricing
FREE_PLANNER = "gemini:gemini-3.6-flash"
DEMO = "fake:demo"
NOTE = (
    "free_only is on: paid models are refused. Airborne cannot see whether your Google project has billing "
    "turned on. Keep billing off to stay free: https://ai.google.dev/gemini-api/docs/pricing"
)
# Google serves these only to projects with billing (same page).
_PAID_GEMINI = ("gemini-4-carbon", "gemini-4-neon", "gemini-3.1-pro")
_GOOGLE = frozenset({"gemini", "google", "gemini-live", "gemini-duplex", "gemini-decision", "gemini-computer-use"})


def is_free(kind: str, spec: str, cfg: Config) -> bool:
    vendor, rest = split_spec(spec or "")
    if vendor in ("structured", "jev") and rest.startswith("openrouter"):
        return rest.endswith(":free")
    if vendor == "structured":
        return is_free("provider", rest, cfg)
    if vendor in _GOOGLE and rest.startswith(_PAID_GEMINI):
        return False
    if vendor in _GOOGLE or vendor == "openrouter" and rest.endswith(":free"):
        return True
    return stt_is_local(spec, cfg) if kind == "speech" else is_local(kind, spec, cfg)


def check(kind: str, spec: str, cfg: Config) -> None:
    """ConfigError when `spec` could cost money and free_only is on."""
    if getattr(cfg, "free_only", False) and spec and not is_free(kind, spec, cfg):
        raise ConfigError(
            f"{kind} {spec} is a paid service and free_only is on. Use a Gemini key, an OpenRouter model "
            "ending in :free, or a model on this computer (or set free_only = false in your own config file)"
        )


def apply(cfg: Config) -> None:
    """Free choices for whatever the user did not name; ConfigError for a paid
    one they did name."""
    if "free_only" not in cfg.named:
        cfg.free_only = DEFAULT_ON
    if not cfg.free_only:
        return
    if "provider" not in cfg.named:
        cfg.provider = FREE_PLANNER if cfg.api_key("gemini") else DEMO
    if "decider" not in cfg.named:
        cfg.decider = "local"
    if "stt" not in cfg.named and not is_free("speech", cfg.stt, cfg):
        cfg.stt = "off"
    check("provider", cfg.provider, cfg)
    check("decider", cfg.decider, cfg)
    check("speech", cfg.stt, cfg)
    if "live_provider" in cfg.named:
        check("live provider", cfg.live_provider, cfg)

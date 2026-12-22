"""Refuse paid models while free_only is on."""

from __future__ import annotations

from airborne.config import Config, ConfigError, split_spec

FREE_GEMINI = "gemini:gemini-3.6-flash"
DEMO = "fake:demo"


def allowed(spec: str, cfg: Config) -> bool:
    if not cfg.free_only:
        return True
    vendor, model = split_spec(spec)
    if vendor in {"fake", "local", "heuristic", "none"}:
        return True
    if vendor in {"gemini", "google"}:
        return True
    if vendor == "openrouter" and model.endswith(":free"):
        return True
    if vendor in {"ollama", "lmstudio", "vllm", "openai-compatible"}:
        try:
            host = cfg.base_url(vendor)
        except Exception:
            return False
        return "127.0.0.1" in host or "localhost" in host
    return False


def require_free(spec: str, cfg: Config) -> None:
    if not allowed(spec, cfg):
        raise ConfigError(f"{spec} is not allowed while free_only is on")


def default_provider(cfg: Config) -> str:
    if cfg.api_key("gemini"):
        return FREE_GEMINI
    return DEMO

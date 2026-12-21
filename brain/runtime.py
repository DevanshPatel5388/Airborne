"""Build a live session from local config and the OS keychain."""

from __future__ import annotations

from brain.budget import Budget
from brain.config import AirborneConfig, load_config
from brain.keystore import default_keystore
from brain.net.egress import guard_from_config
from brain.paths import data_dir
from brain.pause import PauseSwitch
from brain.providers.demo import DemoProvider
from brain.providers.models import cached_free_models
from brain.providers.quota import QuotaBook
from brain.providers.router import FreeRouter
from brain.session import Session


def load_runtime_config() -> AirborneConfig:
    """Load the user config when present, otherwise the repo defaults."""

    local = data_dir() / "config.toml"
    if local.exists():
        return load_config(local)
    return load_config()


def build_session(*, pause: PauseSwitch | None = None) -> Session:
    """Return a session using free providers, or the demo planner if none are set."""

    pause = pause or PauseSwitch()
    config = load_runtime_config()
    budget = Budget(max_requests=config.max_requests_per_task)
    store = default_keystore()
    keys = {
        name: key
        for name in config.free_providers
        if (key := store.get_named(name))
    }
    if not keys:
        return Session(DemoProvider(), pause=pause, budget=budget)
    guard = guard_from_config(config)
    router = FreeRouter(
        guard=guard,
        keys=keys,
        models={
            "gemini": config.gemini_model,
            "openrouter": config.openrouter_planner,
            "cloudflare": config.cloudflare_planner,
        },
        decision_models={
            "groq": config.groq_model,
            "openrouter": config.openrouter_decision,
            "cloudflare": config.cloudflare_decision,
        },
        account_id=config.cloudflare_account_id,
        quota=QuotaBook(limits=config.quota_limits),
        extra_models=cached_free_models(),
        vision={
            "gemini": config.gemini_vision,
            "openrouter": config.openrouter_planner_vision,
            "cloudflare": config.cloudflare_planner_vision,
            "groq": config.groq_vision,
        },
    )
    return Session(router, pause=pause, budget=budget)

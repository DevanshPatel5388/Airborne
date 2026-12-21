"""Build a live session from local config and the OS keychain."""

from __future__ import annotations

from brain.budget import Budget
from brain.config import AirborneConfig, load_config
from brain.keystore import default_keystore
from brain.net.egress import guard_from_config
from brain.paths import data_dir
from brain.pause import PauseSwitch
from brain.providers.demo import DemoProvider
from brain.providers.factory import build_provider
from brain.session import Session


def load_runtime_config() -> AirborneConfig:
    """Load the user config when present, otherwise the repo defaults."""

    local = data_dir() / "config.toml"
    if local.exists():
        return load_config(local)
    return load_config()


def build_session(*, pause: PauseSwitch | None = None) -> Session:
    """Return a session using the configured provider, or the mock if unset."""

    pause = pause or PauseSwitch()
    config = load_runtime_config()
    budget = Budget(limit_usd=config.per_task_usd)
    name = config.provider.name or "demo"
    if name in {"", "demo"}:
        return Session(DemoProvider(), pause=pause, budget=budget)
    if name == "local":
        guard = guard_from_config(config)
        provider = build_provider(
            name="local",
            guard=guard,
            api_key="local",
            model=config.provider.planner_model or "local",
            base_url=config.provider.base_url or "http://127.0.0.1:11434/v1",
        )
        return Session(provider, pause=pause, budget=budget)
    key = default_keystore().get()
    if name and key and config.provider.planner_model:
        guard = guard_from_config(config)
        provider = build_provider(
            name=name,
            guard=guard,
            api_key=key,
            model=config.provider.planner_model,
            base_url=config.provider.base_url,
        )
        return Session(provider, pause=pause, budget=budget)
    return Session(DemoProvider(), pause=pause, budget=budget)

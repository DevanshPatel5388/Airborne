"""Config loading for Milestone 1."""

from pathlib import Path

from brain.config import load_config

ROOT = Path(__file__).resolve().parent.parent


def test_default_config_has_no_provider_and_no_secrets() -> None:
    config = load_config(ROOT / "config.toml")
    assert config.provider.name == "demo"
    assert config.companion_name == "Keshav"
    assert config.pause_hotkey == "ctrl+alt+p"
    assert config.push_to_talk == "ctrl+space"
    text = (ROOT / "config.toml").read_text(encoding="utf-8").lower()
    assert "api_key" not in text
    assert "sk-" not in text

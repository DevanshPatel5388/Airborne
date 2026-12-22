"""free_only refuses paid model specs."""

import pytest

from airborne.config import Config, ConfigError
from airborne.privacy.free import default_provider, require_free


def test_paid_specs_are_refused_and_free_specs_are_allowed() -> None:
    cfg = Config()
    assert cfg.free_only is True
    require_free("fake:demo", cfg)
    require_free("gemini:gemini-3.6-flash", cfg)
    require_free("openrouter:google/gemma:free", cfg)
    with pytest.raises(ConfigError, match="free_only"):
        require_free("openrouter:anthropic/claude-haiku-5.5", cfg)
    with pytest.raises(ConfigError, match="free_only"):
        require_free("openai:gpt-6-luna", cfg)


def test_default_provider_is_demo_without_a_gemini_key(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GEMINI_API_KEY", raising=False)
    assert default_provider(Config()) == "fake:demo"

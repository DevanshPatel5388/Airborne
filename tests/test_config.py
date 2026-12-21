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
    assert config.redact_contact_info is True
    text = (ROOT / "config.toml").read_text(encoding="utf-8").lower()
    assert "api_key" not in text
    assert "sk-" not in text


def test_settings_toggle_writes_contact_info_flag(tmp_path: Path) -> None:
    from brain.config import load_config
    from brain.settings import set_redact_contact_info

    path = tmp_path / "config.toml"
    set_redact_contact_info(False, path)
    assert load_config(path).redact_contact_info is False
    set_redact_contact_info(True, path)
    assert load_config(path).redact_contact_info is True

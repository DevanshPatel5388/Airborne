"""User settings persist to the Airborne data folder."""

from brain.config import load_config
from brain.settings_store import read_user_values, save_user_values, user_config_path


def test_settings_round_trip(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    values = read_user_values()
    values["free.gemini_model"] = "gemini-2.5-flash"
    values["budget.max_requests_per_task"] = "12"
    values["mode.default"] = "guide"
    values["hotkeys.pause"] = "ctrl+alt+p"
    path = save_user_values(values)
    assert path == user_config_path()
    loaded = load_config(path)
    assert loaded.max_requests_per_task == 12
    assert loaded.default_mode == "guide"
    assert loaded.gemini_model == "gemini-2.5-flash"
    assert "privacy.blocklist_file" in values
    assert "free.limits.gemini" in values
    assert "capture.crop_active_window" in values


def test_saved_free_key_enables_the_router(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    from brain.settings_store import enable_free_providers

    enable_free_providers(["gemini"])
    loaded = load_config(user_config_path())
    assert "gemini" in loaded.free_providers
    assert loaded.provider.name == "router"

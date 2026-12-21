"""Windows Ctrl+letter hotkeys, RAM sampling, and setup guards."""

from pathlib import Path

from brain.cli import _ram_mb

from airborne_shell.hotkeys import HotkeyEngine, normalize_key, parse_hotkey


class FakeKey:
    """pynput-like key. Windows reports Ctrl+P as char '\\x10' with vk 0x50."""

    def __init__(self, *, char: str | None = None, vk: int | None = None, name: str | None = None):
        self.char = char
        self.vk = vk
        self.name = name


def _engine(**kwargs) -> tuple[HotkeyEngine, dict[str, int]]:
    counts = {"pause": 0, "private": 0}

    def pause() -> None:
        counts["pause"] += 1

    def private() -> None:
        counts["private"] += 1

    engine = HotkeyEngine(on_pause=pause, on_private=private, **kwargs)
    return engine, counts


def test_windows_ctrl_alt_p_fires_pause_once() -> None:
    engine, counts = _engine()
    engine.press(FakeKey(name="ctrl_l", vk=0xA2))
    engine.press(FakeKey(name="alt_l", vk=0xA4))
    letter = FakeKey(char="\x10", vk=0x50)
    assert normalize_key(letter) == "p"
    engine.press(letter)
    engine.press(letter)
    assert counts["pause"] == 1
    engine.release(FakeKey(name="ctrl_l"))
    engine.press(FakeKey(name="ctrl_l"))
    engine.press(FakeKey(name="alt_l"))
    engine.press(letter)
    assert counts["pause"] == 2


def test_windows_ctrl_alt_m_fires_private_once() -> None:
    engine, counts = _engine()
    engine.press(FakeKey(name="ctrl_l"))
    engine.press(FakeKey(name="alt_l"))
    letter = FakeKey(char="\r", vk=0x4D)
    assert normalize_key(letter) == "m"
    engine.press(letter)
    engine.press(letter)
    assert counts["private"] == 1


def test_custom_hotkey_from_config() -> None:
    engine, counts = _engine(pause="ctrl+shift+p")
    assert parse_hotkey("ctrl+shift+p") == frozenset({"ctrl", "shift", "p"})
    engine.press(FakeKey(name="ctrl_l"))
    engine.press(FakeKey(name="shift_l"))
    engine.press(FakeKey(char="\x10", vk=0x50))
    assert counts["pause"] == 1


def test_modifier_release_clears_stuck_keys() -> None:
    engine, counts = _engine()
    engine.press(FakeKey(name="ctrl_l"))
    engine.press(FakeKey(name="alt_l"))
    engine.press(FakeKey(vk=0x50))
    engine.release(FakeKey(name="alt_l"))
    assert engine.current == set()
    engine.press(FakeKey(vk=0x50))
    assert counts["pause"] == 1


def test_windows_ctrl_space_starts_and_ends_talk() -> None:
    started = {"n": 0}
    ended = {"n": 0}
    engine = HotkeyEngine(
        on_pause=lambda: None,
        on_talk_start=lambda: started.__setitem__("n", started["n"] + 1),
        on_talk_end=lambda: ended.__setitem__("n", ended["n"] + 1),
    )
    engine.press(FakeKey(name="ctrl_l", vk=0xA2))
    space = FakeKey(char=" ", vk=0x20)
    engine.press(space)
    engine.press(space)
    assert started["n"] == 1
    engine.release(space)
    assert ended["n"] == 1


def test_esc_counts_twice_from_name_and_vk() -> None:
    stamps: list[float] = []
    engine = HotkeyEngine(on_pause=lambda: None, on_esc=stamps.append)
    engine.press(FakeKey(name="esc", vk=0x1B))
    engine.release(FakeKey(name="esc", vk=0x1B))
    engine.press(FakeKey(vk=0x1B))
    assert len(stamps) == 2


def test_hotkey_debug_formats_simulated_events() -> None:
    from airborne_shell.hotkey_debug import DebugRecorder

    recorder = DebugRecorder()
    press = recorder.press(FakeKey(name="ctrl_l", vk=0xA2))
    space = recorder.press(FakeKey(char=None, vk=0x20))
    release = recorder.release(FakeKey(vk=0x1B))
    assert "press name=ctrl_l" in press
    assert "vk=32" in space
    assert "held=[ctrl]" in space
    assert release.startswith("release ")
    assert "vk=27" in release


def test_reported_ram_is_above_zero() -> None:
    assert _ram_mb() > 0


def test_setup_script_checks_python_and_exit_codes() -> None:
    text = Path("scripts/setup.ps1").read_text(encoding="utf-8")
    assert "3.14" in text
    assert "py -" in text or '"3.13"' in text
    assert "$LASTEXITCODE" in text
    assert "Setup complete" in text
    assert "Tesseract-OCR" in text
    assert "Delete the .venv" in text
    assert "2>$null" in text

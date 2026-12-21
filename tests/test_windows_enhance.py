"""Windows shell enhancements that can run without a Windows desktop."""

from brain.planner.instant import parse_instant
from PIL import Image
from tests.helpers import png_bytes

from airborne_shell.capture import downscale
from airborne_shell.desktop import snapshot
from airborne_shell.runtime import ShellRuntime


def test_instant_tab_and_zoom_commands() -> None:
    assert parse_instant("next tab") == ["press ctrl+tab"]
    assert parse_instant("previous tab") == ["press ctrl+shift+tab"]
    assert parse_instant("zoom in") == ["press ctrl+="]
    assert parse_instant("zoom out") == ["press ctrl+-"]


def test_desktop_snapshot_is_safe_off_windows() -> None:
    desk = snapshot()
    assert desk.window.focused is True


def test_downscale_caps_longest_edge() -> None:
    image = Image.new("RGB", (2000, 1000), (1, 2, 3))
    small = downscale(image, 1024)
    assert max(small.size) == 1024


def test_runtime_uses_desktop_title_for_auto_pause() -> None:
    runtime = ShellRuntime()
    frame = png_bytes()
    result = runtime.grab(frame, window_title="Wealthsimple - Sign in", app_name="chrome")
    assert result is None
    assert runtime.pause.paused is True


def test_mode_switch_stays_in_known_modes() -> None:
    runtime = ShellRuntime()
    runtime.set_mode("guide")
    assert runtime.executor.mode == "guide"
    runtime.set_mode("nope")
    assert runtime.executor.mode == "guide"

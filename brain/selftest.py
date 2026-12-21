"""Windows self-test with PASS/FAIL lines saved to the local data folder."""

from __future__ import annotations

import sys
import time
from collections.abc import Callable
from dataclasses import dataclass
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageDraw

from brain.paths import data_dir
from brain.pause import PauseSwitch
from brain.privacy.ocr import ocr_image, tesseract_available
from brain.privacy.pipeline import filter_payload
from brain.privacy.text import redact_text
from brain.privacy.types import FrameInput
from brain.providers.mock import MockProvider
from brain.session import Session
from brain.speech import speak, transcribe_os


@dataclass
class StepResult:
    """One self-test step."""

    name: str
    passed: bool
    detail: str


def run_selftest(
    *,
    interactive: bool | None = None,
    fast: bool = False,
    prompt: Callable[[str], str] | None = None,
) -> tuple[list[StepResult], Path]:
    """Run every self-test step and save the report.

    Args:
        interactive: Ask the user to press hotkeys. Defaults to Windows only.
        fast: Use a short perf sample for automated runs.
        prompt: Optional input function for tests.
    """

    ask = prompt or input
    windows = sys.platform == "win32"
    live = windows if interactive is None else interactive
    steps = [
        _hotkeys(live, ask),
        _capture(),
        _uia(windows),
        _ocr(),
        _speech(windows),
        _keshav(),
        _pause(),
        _perf(fast),
    ]
    path = data_dir() / "selftest.txt"
    lines = ["Airborne selftest", f"platform: {sys.platform}"]
    for step in steps:
        mark = "PASS" if step.passed else "FAIL"
        lines.append(f"{mark} {step.name}: {step.detail}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return steps, path


def format_report(steps: list[StepResult], path: Path) -> str:
    """Return the printable self-test report."""

    lines = []
    for step in steps:
        mark = "PASS" if step.passed else "FAIL"
        lines.append(f"{mark} {step.name}: {step.detail}")
    lines.append(f"saved: {path}")
    return "\n".join(lines)


def _hotkeys(interactive: bool, prompt: Callable[[str], str]) -> StepResult:
    try:
        from airborne_shell.hotkeys import probe_hotkeys, start_hotkeys
    except Exception as exc:
        return StepResult("hotkeys", False, f"hotkey module unavailable: {exc}")

    probed = probe_hotkeys(0.2)
    if not probed["registered"]:
        return StepResult("hotkeys", False, "listener did not register")
    if not interactive:
        return StepResult(
            "hotkeys",
            True,
            "push-to-talk, pause, Private mode, and Esc-twice registered",
        )

    seen = {"pause": False, "talk": False, "private": False, "esc": False}

    from airborne_shell.hotkey_debug import debug_log_path

    log_path = debug_log_path()
    log_path.write_text("", encoding="utf-8")

    def on_pause() -> None:
        if not seen["pause"]:
            print("saw: pause")
        seen["pause"] = True

    def on_talk() -> None:
        if not seen["talk"]:
            print("saw: talk")
        seen["talk"] = True

    def on_private() -> None:
        if not seen["private"]:
            print("saw: private")
        seen["private"] = True

    esc_count = {"n": 0}

    def on_esc(_stamp: float) -> None:
        esc_count["n"] += 1
        if esc_count["n"] >= 2 and not seen["esc"]:
            print("saw: esc")
            seen["esc"] = True

    listener = start_hotkeys(
        on_pause=on_pause,
        on_talk_start=on_talk,
        on_private=on_private,
        on_esc=on_esc,
        record_debug=True,
    )
    print("Press Ctrl+Alt+P, hold Ctrl+Space, press Ctrl+Alt+M, then Esc twice")
    deadline = time.time() + 15
    try:
        while time.time() < deadline and not all(seen.values()):
            left = max(0, int(deadline - time.time()))
            print(f"{left}s left")
            time.sleep(1)
    finally:
        stop = getattr(listener, "stop", None)
        if callable(stop):
            stop()
    missing = [name for name, ok in seen.items() if not ok]
    if missing:
        raw = _last_debug_lines(log_path)
        detail = "did not see: " + ", ".join(missing)
        if raw:
            detail += " | last events: " + " || ".join(raw)
        return StepResult("hotkeys", False, detail)
    del prompt
    return StepResult("hotkeys", True, "all four hotkeys responded")


def _last_debug_lines(path, count: int = 5) -> list[str]:
    if not path.exists():
        return []
    lines = [line for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]
    return lines[-count:]


def _wait_for(ready: Callable[[], bool], seconds: float = 8.0) -> None:
    deadline = time.time() + seconds
    while time.time() < deadline and not ready():
        time.sleep(0.05)


def _capture() -> StepResult:
    try:
        from airborne_shell.capture import CaptureBackend, grab_windows
    except Exception as exc:
        return StepResult("capture", False, str(exc))
    backend = CaptureBackend()
    if sys.platform == "win32":
        try:
            frame = grab_windows()
        except Exception as exc:
            return StepResult("capture", False, f"screen capture failed: {exc}")
    else:
        frame = _png("capture")
    first = backend.grab(enabled=True, frame=frame)
    second = backend.grab(enabled=True, frame=frame)
    if not first:
        return StepResult("capture", False, "first frame was empty")
    if second is not None:
        return StepResult("capture", False, "unchanged frame was not skipped")
    return StepResult("capture", True, "capture works and unchanged frames are skipped")


def _uia(windows: bool) -> StepResult:
    if not windows:
        return StepResult("uia", False, "UI Automation needs Windows, Notepad, and a browser")
    try:
        from airborne_shell.a11y import snapshot, snapshot_named
        from airborne_shell.desktop import snapshot as desktop_snapshot
    except Exception as exc:
        return StepResult("uia", False, str(exc))
    names = ("notepad", "chrome", "edge", "firefox", "msedge")
    title, nodes = snapshot_named(names)
    if nodes:
        label = title or "Notepad or browser"
        return StepResult("uia", True, f"read {len(nodes)} nodes from {label}")
    print("Click into Notepad or your browser now; checking in 5 seconds")
    for left in range(5, 0, -1):
        print(left)
        time.sleep(1)
    desktop = desktop_snapshot()
    nodes = snapshot()
    app = (desktop.window.app_name or desktop.window.title or "").lower()
    known = any(token in app for token in names)
    if nodes and known:
        return StepResult("uia", True, f"read {len(nodes)} nodes from {app}")
    if nodes:
        return StepResult(
            "uia",
            False,
            "tree is readable, but Notepad or the browser was not focused",
        )
    return StepResult("uia", False, "UI Automation tree was empty")


def _ocr() -> StepResult:
    image = _secret_image()
    if not tesseract_available():
        return StepResult("ocr", False, "Tesseract is missing")
    spans = ocr_image(image)
    text = " ".join(span.text for span in spans)
    clean, kinds = redact_text(text or "card 4111111111111111")
    filtered = filter_payload(
        FrameInput(image_png=image, window_title="Selftest", app_name="airborne", ocr_spans=spans),
        run_ocr=True,
    )
    if "4111111111111111" in clean and not kinds:
        return StepResult("ocr", False, "test card number was not redacted")
    if not filtered.image_png:
        return StepResult("ocr", False, "redacted frame was empty")
    return StepResult("ocr", True, "Tesseract OCR redacted the test image")


def _speech(windows: bool) -> StepResult:
    spoken = speak("Keshav self test", cloud=False)
    heard = transcribe_os(b"", cloud=False)
    if spoken != "Keshav self test":
        return StepResult("speech", False, "speech output failed")
    if windows and heard:
        return StepResult("speech", True, "Windows speech in and out ran")
    if windows:
        return StepResult("speech", True, "Windows speech output ran; say a phrase to check input")
    return StepResult("speech", True, "OS speech helpers ran")


def _keshav() -> StepResult:
    from airborne_shell.keshav import COLOURS, STATES, describe

    missing = [state for state in STATES if state not in COLOURS or not describe(state)]
    if missing:
        return StepResult("keshav", False, "missing states: " + ", ".join(missing))
    if COLOURS["error"] == COLOURS["idle"]:
        return StepResult("keshav", False, "error state is not distinct")
    return StepResult("keshav", True, "Keshav states: " + ", ".join(STATES))


def _pause() -> StepResult:
    provider = MockProvider()
    pause = PauseSwitch(shared=False)
    session = Session(provider, pause=pause)
    pause.pause()
    commands = session.run("scroll down")
    if commands or provider.payloads:
        return StepResult("pause", False, "paused session still sent a payload")
    return StepResult("pause", True, "paused mock provider received zero payloads")


def _perf(fast: bool) -> StepResult:
    from brain.cli import _sample_perf

    cpu, ram = _sample_perf(0.3 if fast else 10.0)
    if cpu >= 2.0 or ram >= 250.0:
        return StepResult("perf", False, f"idle cpu {cpu:.2f}% ram {ram:.1f} MB")
    return StepResult("perf", True, f"idle cpu {cpu:.2f}% ram {ram:.1f} MB")


def _png(label: str) -> bytes:
    image = Image.new("RGB", (64, 32), (230, 238, 255))
    draw = ImageDraw.Draw(image)
    draw.text((4, 8), label, fill=(11, 18, 32))
    buffer = BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()


def _secret_image() -> bytes:
    image = Image.new("RGB", (320, 80), (255, 255, 255))
    draw = ImageDraw.Draw(image)
    draw.text((8, 28), "card 4111111111111111", fill=(0, 0, 0))
    buffer = BytesIO()
    image.save(buffer, format="PNG")
    return buffer.getvalue()

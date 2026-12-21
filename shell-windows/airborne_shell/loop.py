"""Windows capture and command loop. Dry-run unless Drive is allowed."""

from __future__ import annotations

import base64
import time

from brain.paths import data_dir
from brain.planner.instant import parse_instant
from brain.speech import speak

from airborne_shell.consent import has_consent
from airborne_shell.desktop import snapshot as desktop_snapshot
from airborne_shell.link import BrainLink
from airborne_shell.runtime import ShellRuntime


def run_loop(runtime: ShellRuntime, *, once: bool = False) -> None:
    """Capture frames, send safe frames to the brain, and execute commands."""

    if runtime.live and not has_consent():
        return
    link = _connect()
    try:
        while True:
            runtime.sync_pause()
            if runtime.pause.paused:
                runtime.state = "paused"
                if once:
                    return
                time.sleep(0.2)
                continue
            desktop = desktop_snapshot()
            frame = runtime.grab(
                window_title=desktop.window.title,
                app_name=desktop.window.app_name,
            )
            if frame and link is not None:
                link.send(
                    "frame",
                    {
                        "png_b64": base64.b64encode(frame).decode("ascii"),
                        "changed": True,
                        "window_title": desktop.window.title,
                        "app_name": desktop.window.app_name,
                    },
                )
            if once:
                return
            time.sleep(0.5)
    finally:
        if link is not None:
            link.close()


def handle_user_text(runtime: ShellRuntime, text: str, link: BrainLink | None) -> str:
    """Send typed or spoken text to the brain and apply the returned command."""

    if runtime.pause.paused:
        return "paused"
    instant = parse_instant(text)
    if instant:
        result = "idle"
        for line in instant:
            result = runtime.act(line)
        return result
    if link is None:
        speak("Keshav is ready")
        return "idle"
    reply = link.send("user_text", {"text": text})
    if reply["type"] == "confirm":
        runtime.pending_confirm = str(reply["payload"].get("line") or "")
        return "confirm"
    if reply["type"] == "command":
        line = str(reply["payload"].get("line") or "")
        return runtime.act(line)
    return str(reply["type"])


def _connect() -> BrainLink | None:
    token_path = data_dir() / "session.token"
    port_path = data_dir() / "session.port"
    if not token_path.exists() or not port_path.exists():
        return None
    token = token_path.read_text(encoding="utf-8").strip()
    port = int(port_path.read_text(encoding="utf-8").strip())
    link = BrainLink("127.0.0.1", port, token)
    hello = link.open()
    if hello.get("type") != "hello_ok":
        link.close()
        return None
    return link

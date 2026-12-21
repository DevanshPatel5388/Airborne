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
from airborne_shell.voice import VoiceSession, listen_once


def run_loop(runtime: ShellRuntime, *, once: bool = False) -> None:
    """Capture frames, send safe frames to the brain, and run live talk."""

    if runtime.live and not has_consent():
        return
    link = _connect()
    voice = VoiceSession()
    try:
        while runtime.running:
            host = getattr(runtime, "brain_host", None)
            if host is not None and host.restart_if_dead():
                if link is not None:
                    link.close()
                link = _connect()
            runtime.sync_pause()
            if runtime.pause.paused:
                runtime.state = "paused"
                voice.live = False
                if once:
                    return
                time.sleep(0.2)
                continue
            desktop = desktop_snapshot()
            frame = runtime.grab(
                window_title=desktop.window.title,
                app_name=desktop.window.app_name,
            )
            port_path = data_dir() / "session.port"
            if link is not None and port_path.exists():
                current_port = int(port_path.read_text(encoding="utf-8").strip())
                if current_port != link.port:
                    link.close()
                    link = _connect()
            if frame and link is not None:
                link.send(
                    "frame",
                    {
                        "png_b64": base64.b64encode(frame).decode("ascii"),
                        "changed": True,
                        "window_title": desktop.window.title,
                        "app_name": desktop.window.app_name,
                        "nodes": _node_payload(runtime.last_nodes),
                    },
                )
            if runtime.live_talk and not runtime.pause.paused:
                runtime.state = "listening"
                text = listen_once()
                if text:
                    _apply_reply(runtime, handle_user_text(runtime, text, link), text)
            if once:
                return
            time.sleep(0.35 if runtime.live_talk else 0.5)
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
        speak("Keshav is on it")
        return result
    if link is None:
        speak("Keshav is ready")
        return "idle"
    from airborne_shell.task import run_planned_task

    planned = run_planned_task(runtime, text, link)
    if planned.stop_reason == "needs approval":
        return "confirm"
    if planned.stop_reason == "blocked":
        return "block"
    if planned.stop_reason == "paused":
        return "paused"
    if any("Free quota used up" in step.command for step in planned.steps):
        runtime.quota_used_up = True
        runtime.state = "quota"
    return planned.stop_reason or "done"


def send_talk(runtime: ShellRuntime, audio: bytes, link: BrainLink | None) -> str:
    """Send push-to-talk audio to the brain, or transcribe locally."""

    if runtime.pause.paused:
        return "paused"
    if link is None:
        from airborne_shell.voice import VoiceSession

        text = VoiceSession().transcribe(audio)
        runtime.last_transcript = text
        return handle_user_text(runtime, text, None) if text else "idle"
    reply = link.send(
        "audio",
        {
            "wav_b64": base64.b64encode(audio).decode("ascii"),
            "live": runtime.live_talk,
        },
    )
    if reply["type"] == "transcript":
        text = str(reply["payload"].get("text") or "")
        runtime.last_transcript = text
        return handle_user_text(runtime, text, link) if text else "idle"
    if reply["type"] == "command":
        line = str(reply["payload"].get("line") or "")
        return runtime.act(line)
    return str(reply["type"])


def _apply_reply(runtime: ShellRuntime, result: str, text: str) -> None:
    if result == "confirm":
        speak("Keshav needs your confirmation")
    elif result not in {"idle", "paused"}:
        speak(f"Keshav heard {text}")


def _node_payload(nodes: list) -> list[dict[str, object]]:
    """Send control names and bounds. Password fields are omitted."""

    payload = []
    for node in nodes:
        if getattr(node, "is_password", False):
            continue
        bounds = None
        if node.bounds is not None:
            bounds = [node.bounds.x, node.bounds.y, node.bounds.w, node.bounds.h]
        payload.append(
            {
                "role": node.role,
                "name": node.name,
                "bounds": bounds,
                "enabled": node.enabled,
                "element_id": node.element_id,
            }
        )
    return payload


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

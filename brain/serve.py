"""Local brain server. WebSocket on 127.0.0.1, random high port, session token."""

from __future__ import annotations

import base64
import secrets
import threading
from typing import Any

from brain.net.local import LocalWebSocket, accept_once, send_json, serve
from brain.pause import PauseSwitch
from brain.privacy.types import FrameInput
from brain.protocol import decode, envelope
from brain.runtime import build_session
from brain.session import Session


class BrainServer:
    """Loopback WebSocket brain."""

    def __init__(
        self,
        host: str = "127.0.0.1",
        port: int = 0,
        session: Session | None = None,
    ) -> None:
        self.token = secrets.token_hex(16)
        self.pause = PauseSwitch()
        self.session = session or build_session(pause=self.pause)
        self.last_frame: FrameInput | None = None
        self.pending_confirm: str | None = None
        self._sock = serve(host, port, self._unused)
        self.host = host
        self.port = int(self._sock.getsockname()[1])
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None

    def start(self) -> None:
        self._thread = threading.Thread(target=self._loop, daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._stop.set()
        try:
            self._sock.close()
        except OSError:
            return

    def _unused(self, _ws: LocalWebSocket) -> None:
        return

    def _loop(self) -> None:
        while not self._stop.is_set():
            ws = accept_once(self._sock)
            if ws is None:
                continue
            threading.Thread(target=self._client, args=(ws,), daemon=True).start()

    def _client(self, ws: LocalWebSocket) -> None:
        authed = False
        try:
            while True:
                raw = ws.recv_text()
                if raw is None:
                    return
                if raw == "":
                    continue
                try:
                    message = decode(raw)
                except ValueError:
                    send_json(ws, envelope("hello_deny", {"reason": "bad envelope"}))
                    return
                reply = self.handle(message, authed)
                if message["type"] == "hello" and reply["type"] == "hello_ok":
                    authed = True
                send_json(ws, reply)
                if reply["type"] == "hello_deny":
                    return
        finally:
            ws.close()

    def handle(self, message: dict[str, Any], authed: bool) -> dict[str, Any]:
        """Handle one protocol message."""

        msg_type = str(message["type"])
        payload = dict(message.get("payload") or {})
        if msg_type == "hello":
            token = str(payload.get("token") or "")
            version = payload.get("protocol_version")
            if token != self.token or version != 1:
                return envelope("hello_deny", {"reason": "auth or version"})
            return envelope("hello_ok", {"role": "brain"})
        if not authed:
            return envelope("hello_deny", {"reason": "hello required"})
        if self.pause.paused() and msg_type not in {"pause", "resume", "stop"}:
            return envelope("state", {"name": "paused"})
        if msg_type == "pause":
            self.pause.pause()
            return envelope("state", {"name": "paused"})
        if msg_type == "resume":
            self.pause.resume()
            return envelope("state", {"name": "idle"})
        if msg_type == "stop":
            self.pause.pause()
            self.pending_confirm = None
            return envelope("state", {"name": "idle", "detail": "stopped"})
        if msg_type == "frame":
            raw = str(payload.get("png_b64") or payload.get("jpeg_b64") or "")
            if raw:
                image = base64.b64decode(raw)
                self.last_frame = FrameInput(
                    image_png=image,
                    window_title=str(payload.get("window_title") or ""),
                    app_name=str(payload.get("app_name") or ""),
                    url=str(payload.get("url") or ""),
                )
            return envelope("state", {"name": "thinking"})
        if msg_type == "confirm_reply":
            approved = bool(payload.get("approved"))
            command = self.pending_confirm
            self.pending_confirm = None
            if approved and command:
                return envelope("command", {"line": command, "verdict": "safe"})
            return envelope("state", {"name": "idle", "detail": "cancelled"})
        if msg_type in {"user_text", "transcript"}:
            text = str(payload.get("text") or "")
            commands = self.session.run(text, self.last_frame)
            if not commands:
                return envelope("state", {"name": "done"})
            line, verdict = commands[0]
            if verdict == "confirm":
                self.pending_confirm = line
                return envelope("confirm", {"line": line, "reason": "needs approval"})
            if verdict == "block":
                return envelope("error", {"detail": "blocked by safety gate"})
            return envelope("command", {"line": line, "verdict": verdict, "all": commands})
        return envelope("error", {"detail": f"unhandled {msg_type}"})


def start_brain(
    host: str = "127.0.0.1",
    port: int = 0,
    session: Session | None = None,
) -> tuple[BrainServer, str, int]:
    """Start a local brain WebSocket server. Returns server, token, and port."""

    server = BrainServer(host, port, session=session)
    server.start()
    return server, server.token, server.port

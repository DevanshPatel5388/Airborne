"""Local brain server. WebSocket on 127.0.0.1, random high port, session token."""

from __future__ import annotations

import secrets
import threading
from typing import Any

from brain.net.local import LocalWebSocket, accept_once, send_json, serve
from brain.pause import PauseSwitch
from brain.protocol import decode, envelope
from brain.providers.mock import MockProvider
from brain.session import Session


class BrainServer:
    """Loopback WebSocket brain."""

    def __init__(self, host: str = "127.0.0.1", port: int = 0) -> None:
        self.token = secrets.token_hex(16)
        self.pause = PauseSwitch()
        self.session = Session(MockProvider(), pause=self.pause)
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
        if msg_type == "pause":
            self.pause.pause()
            return envelope("state", {"name": "paused"})
        if msg_type == "resume":
            self.pause.resume()
            return envelope("state", {"name": "idle"})
        if msg_type == "stop":
            self.pause.pause()
            return envelope("state", {"name": "idle", "detail": "stopped"})
        if msg_type in {"user_text", "transcript"}:
            if self.pause.paused():
                return envelope("state", {"name": "paused"})
            text = str(payload.get("text") or "")
            commands = self.session.run(text)
            if commands:
                line, verdict = commands[0]
                return envelope("command", {"line": line, "verdict": verdict, "all": commands})
            return envelope("state", {"name": "done"})
        if msg_type == "frame":
            if self.pause.paused():
                return envelope("state", {"name": "paused"})
            return envelope("state", {"name": "thinking"})
        return envelope("error", {"detail": f"unhandled {msg_type}"})


def start_brain(host: str = "127.0.0.1", port: int = 0) -> tuple[BrainServer, str, int]:
    """Start a local brain WebSocket server. Returns server, token, and port."""

    server = BrainServer(host, port)
    server.start()
    return server, server.token, server.port

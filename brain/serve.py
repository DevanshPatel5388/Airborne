"""Local brain server. Binds to 127.0.0.1 on a random high port."""

from __future__ import annotations

import json
import secrets
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from brain.pause import PauseSwitch
from brain.providers.mock import MockProvider
from brain.session import Session


def start_brain(host: str = "127.0.0.1", port: int = 0) -> tuple[ThreadingHTTPServer, str, int]:
    """Start a local brain HTTP server. Returns server, token, and port."""

    if host not in {"127.0.0.1", "localhost", "::1"}:
        raise ValueError("brain server binds to localhost only")
    token = secrets.token_hex(16)
    pause = PauseSwitch()
    session = Session(MockProvider())

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self) -> None:  # noqa: N802
            if self.headers.get("Authorization") != f"Bearer {token}":
                self.send_response(401)
                self.end_headers()
                return
            length = int(self.headers.get("Content-Length") or 0)
            body = json.loads(self.rfile.read(length) or b"{}")
            if body.get("type") == "pause":
                pause.pause()
                payload = {"paused": True}
            elif body.get("type") == "resume":
                pause.resume()
                payload = {"paused": False}
            else:
                payload = {"commands": session.run(str(body.get("text") or ""))}
            raw = json.dumps(payload).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def log_message(self, format: str, *args: object) -> None:  # noqa: A003
            return

    server = ThreadingHTTPServer((host, port), Handler)
    return server, token, int(server.server_address[1])

"""Shell-side loopback WebSocket client. Never leaves the machine."""

from __future__ import annotations

from brain.net.local import LocalWebSocket, connect, send_json
from brain.protocol import decode, envelope


class BrainLink:
    """Authenticated local session to the brain."""

    def __init__(self, host: str, port: int, token: str) -> None:
        self.host = host
        self.port = port
        self.token = token
        self.ws: LocalWebSocket | None = None

    def open(self) -> dict[str, object]:
        self.ws = connect(self.host, self.port)
        send_json(
            self.ws,
            envelope(
                "hello",
                {"token": self.token, "role": "shell", "protocol_version": 1, "os": "windows"},
            ),
        )
        raw = self.ws.recv_text()
        if raw is None:
            raise ConnectionError("brain closed during hello")
        return decode(raw)

    def send(self, msg_type: str, payload: dict[str, object]) -> dict[str, object]:
        if self.ws is None:
            raise RuntimeError("link is closed")
        send_json(self.ws, envelope(msg_type, payload))
        raw = self.ws.recv_text()
        if raw is None:
            raise ConnectionError("brain closed")
        return decode(raw)

    def close(self) -> None:
        if self.ws is not None:
            self.ws.close()
            self.ws = None

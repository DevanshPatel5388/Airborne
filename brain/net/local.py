"""Loopback-only WebSocket transport for brain and shell.

This module may open sockets, but only to 127.0.0.1, ::1, or localhost.
It never talks to a cloud provider.
"""

from __future__ import annotations

import base64
import hashlib
import os
import socket
import struct
from collections.abc import Callable
from typing import Any

LOOPBACK = frozenset({"127.0.0.1", "::1", "localhost"})
WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"


def assert_loopback(host: str) -> str:
    """Return ``host`` if it is loopback, else raise."""

    if host not in LOOPBACK:
        raise ValueError("local transport binds to loopback only")
    return host


def accept_key(key: str) -> str:
    """Return the Sec-WebSocket-Accept value for a client key."""

    digest = hashlib.sha1((key + WS_GUID).encode("ascii"), usedforsecurity=False).digest()
    return base64.b64encode(digest).decode("ascii")


class LocalWebSocket:
    """One WebSocket connection over an already-accepted loopback socket."""

    def __init__(self, sock: socket.socket, *, client: bool) -> None:
        self.sock = sock
        self.client = client

    def send_text(self, text: str) -> None:
        payload = text.encode("utf-8")
        header = bytearray([0x81])
        mask_bit = 0x80 if self.client else 0
        length = len(payload)
        if length < 126:
            header.append(mask_bit | length)
        elif length < 65536:
            header.append(mask_bit | 126)
            header.extend(struct.pack("!H", length))
        else:
            header.append(mask_bit | 127)
            header.extend(struct.pack("!Q", length))
        if self.client:
            mask = os.urandom(4)
            header.extend(mask)
            payload = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        self.sock.sendall(header + payload)

    def recv_text(self) -> str | None:
        header = _recv_exact(self.sock, 2)
        if header is None:
            return None
        opcode = header[0] & 0x0F
        masked = bool(header[1] & 0x80)
        length = header[1] & 0x7F
        if length == 126:
            ext = _recv_exact(self.sock, 2)
            if ext is None:
                return None
            length = struct.unpack("!H", ext)[0]
        elif length == 127:
            ext = _recv_exact(self.sock, 8)
            if ext is None:
                return None
            length = struct.unpack("!Q", ext)[0]
        mask = b""
        if masked:
            raw_mask = _recv_exact(self.sock, 4)
            if raw_mask is None:
                return None
            mask = raw_mask
        payload = _recv_exact(self.sock, length)
        if payload is None:
            return None
        if masked:
            payload = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        if opcode == 0x8:
            return None
        if opcode != 0x1:
            return ""
        return payload.decode("utf-8")

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            return


def connect(host: str, port: int, timeout: float = 2.0) -> LocalWebSocket:
    """Open a client WebSocket to a loopback brain."""

    assert_loopback(host)
    sock = socket.create_connection((host, port), timeout=timeout)
    key = base64.b64encode(os.urandom(16)).decode("ascii")
    request = (
        f"GET /v1/session HTTP/1.1\r\n"
        f"Host: {host}:{port}\r\n"
        "Upgrade: websocket\r\n"
        "Connection: Upgrade\r\n"
        f"Sec-WebSocket-Key: {key}\r\n"
        "Sec-WebSocket-Version: 13\r\n"
        "\r\n"
    )
    sock.sendall(request.encode("ascii"))
    response = _read_http_headers(sock)
    if "101" not in response.split("\r\n", 1)[0]:
        sock.close()
        raise ConnectionError("brain refused the WebSocket upgrade")
    return LocalWebSocket(sock, client=True)


def serve(
    host: str,
    port: int,
    on_connect: Callable[[LocalWebSocket], None],
) -> socket.socket:
    """Bind a loopback WebSocket server and return the listening socket."""

    assert_loopback(host)
    server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind((host, port))
    server.listen(8)
    server.settimeout(0.5)
    _ = on_connect
    return server


def accept_once(server: socket.socket) -> LocalWebSocket | None:
    """Accept one client and complete the WebSocket handshake."""

    try:
        client, addr = server.accept()
    except TimeoutError:
        return None
    except OSError:
        return None
    if addr[0] not in LOOPBACK:
        client.close()
        return None
    headers = _read_http_headers(client)
    key = ""
    for line in headers.split("\r\n"):
        if line.lower().startswith("sec-websocket-key:"):
            key = line.split(":", 1)[1].strip()
    if not key:
        client.close()
        return None
    response = (
        "HTTP/1.1 101 Switching Protocols\r\n"
        "Upgrade: websocket\r\n"
        "Connection: Upgrade\r\n"
        f"Sec-WebSocket-Accept: {accept_key(key)}\r\n"
        "\r\n"
    )
    client.sendall(response.encode("ascii"))
    return LocalWebSocket(client, client=False)


def _read_http_headers(sock: socket.socket) -> str:
    data = b""
    while b"\r\n\r\n" not in data:
        chunk = sock.recv(1024)
        if not chunk:
            break
        data += chunk
        if len(data) > 16384:
            break
    return data.decode("iso-8859-1")


def _recv_exact(sock: socket.socket, size: int) -> bytes | None:
    buf = b""
    while len(buf) < size:
        chunk = sock.recv(size - len(buf))
        if not chunk:
            return None
        buf += chunk
    return buf


def send_json(ws: LocalWebSocket, message: dict[str, Any]) -> None:
    """Send one protocol envelope."""

    from brain.protocol import encode

    ws.send_text(encode(message))

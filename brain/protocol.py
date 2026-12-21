"""Versioned JSON envelopes for the local brain/shell WebSocket."""

from __future__ import annotations

import json
import time
import uuid
from typing import Any

PROTOCOL_VERSION = 1
MESSAGE_TYPES = frozenset(
    {
        "hello",
        "hello_ok",
        "hello_deny",
        "pause",
        "resume",
        "stop",
        "frame",
        "audio",
        "transcript",
        "user_text",
        "command",
        "command_result",
        "state",
        "confirm",
        "confirm_reply",
        "budget",
        "error",
    }
)


def envelope(
    msg_type: str,
    payload: dict[str, Any] | None = None,
    msg_id: str | None = None,
) -> dict[str, Any]:
    """Build a protocol envelope."""

    if msg_type not in MESSAGE_TYPES:
        raise ValueError(f"unknown message type {msg_type}")
    return {
        "v": PROTOCOL_VERSION,
        "type": msg_type,
        "id": msg_id or str(uuid.uuid4()),
        "ts": time.time(),
        "payload": payload or {},
    }


def encode(message: dict[str, Any]) -> str:
    """Serialize an envelope to JSON."""

    validate(message)
    return json.dumps(message, separators=(",", ":"))


def decode(raw: str) -> dict[str, Any]:
    """Parse and validate an envelope."""

    data = json.loads(raw)
    if not isinstance(data, dict):
        raise ValueError("protocol message must be an object")
    validate(data)
    return data


def validate(message: dict[str, Any]) -> None:
    """Raise ValueError if the envelope is not protocol version 1."""

    if message.get("v") != PROTOCOL_VERSION:
        raise ValueError("unsupported protocol version")
    if message.get("type") not in MESSAGE_TYPES:
        raise ValueError("unknown message type")
    if not message.get("id"):
        raise ValueError("message id is required")
    if not isinstance(message.get("payload"), dict):
        raise ValueError("payload must be an object")

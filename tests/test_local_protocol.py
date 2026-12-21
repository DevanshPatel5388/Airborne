"""Local WebSocket protocol, MCP JSON-RPC, and shell auto-pause."""

from __future__ import annotations

from brain.mcp.server import McpState, handle_rpc
from brain.pause import PauseSwitch
from brain.privacy.types import AccessibleNode, Rect
from brain.providers.mock import MockProvider
from brain.serve import start_brain
from brain.session import Session
from tests.helpers import png_bytes

from airborne_shell.link import BrainLink
from airborne_shell.runtime import ShellRuntime


def test_websocket_hello_and_user_text() -> None:
    server, token, port = start_brain()
    try:
        link = BrainLink("127.0.0.1", port, token)
        hello = link.open()
        assert hello["type"] == "hello_ok"
        reply = link.send("user_text", {"text": "scroll down"})
        assert reply["type"] == "command"
        assert "scroll" in str(reply["payload"].get("line"))
        link.close()
    finally:
        server.stop()


def test_websocket_rejects_bad_token() -> None:
    server, _token, port = start_brain()
    try:
        link = BrainLink("127.0.0.1", port, "wrong-token-value")
        hello = link.open()
        assert hello["type"] == "hello_deny"
        link.close()
    finally:
        server.stop()


def test_mcp_jsonrpc_lists_and_calls_tools(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    pause = PauseSwitch()
    state = McpState("tok", Session(MockProvider(), pause=pause), pause)
    listed = handle_rpc(state, {"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
    names = [tool["name"] for tool in listed["result"]["tools"]]
    assert "airborne_do" in names
    called = handle_rpc(
        state,
        {
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "airborne_status", "arguments": {}},
        },
    )
    assert called["result"]["content"][0]["type"] == "text"


def test_shell_auto_pause_on_password_field() -> None:
    runtime = ShellRuntime()
    frame = png_bytes()
    result = runtime.grab(
        frame,
        nodes=[
            AccessibleNode(
                role="AXSecureTextField",
                value="hidden",
                bounds=Rect(1, 1, 10, 10),
                is_password=True,
            )
        ],
    )
    assert result is None
    assert runtime.pause.paused is True
    assert runtime.grab(frame) is None

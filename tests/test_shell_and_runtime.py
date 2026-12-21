"""Pause, budget stop, MCP auth, vault binding, replay, and shell runtime."""

from __future__ import annotations

import json
import os
import threading
from http.client import HTTPConnection
from pathlib import Path

from brain.mcp.server import McpState, handle_tool, serve_mcp
from brain.pause import PauseSwitch
from brain.providers.mock import MockProvider
from brain.replay.log import TimingLog, replay
from brain.session import Session
from brain.vault.store import Vault
from tests.helpers import png_bytes

from airborne_shell.runtime import ShellRuntime


def test_pause_hotkey_stops_capture_under_100ms() -> None:
    runtime = ShellRuntime()
    frame = png_bytes()
    assert runtime.grab(frame) == frame
    badge = runtime.toggle_pause()
    assert runtime.pause.last_toggle_ms < 100
    assert "Paused" in badge
    assert runtime.grab(frame) is None
    assert runtime.act("scroll 0 0 0 3") == "paused"


def test_esc_twice_kills() -> None:
    runtime = ShellRuntime()
    assert runtime.esc(1.0) is False
    assert runtime.esc(1.4) is True
    assert "kill" in runtime.executor.actions


def test_paused_session_sends_nothing_to_mock_provider(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    provider = MockProvider()
    pause = PauseSwitch()
    pause.pause()
    session = Session(provider, pause=pause)
    assert session.run("scroll down") == []
    assert provider.payloads == []


def test_budget_asks_before_spending_more(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    session = Session(MockProvider())
    session.budget.max_requests = 0
    session.budget.requests = 0
    commands = session.run("hello")
    assert commands[0][1] == "confirm"


def test_mcp_requires_token_and_pause_blocks_do(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    pause = PauseSwitch()
    session = Session(MockProvider(), pause=pause)
    state = McpState("secret-token", session, pause)
    server = serve_mcp("127.0.0.1", 0, state)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        port = server.server_address[1]
        conn = HTTPConnection("127.0.0.1", port, timeout=2)
        conn.request(
            "POST",
            "/mcp",
            body=b'{"tool":"airborne_status"}',
            headers={"Content-Type": "application/json"},
        )
        try:
            response = conn.getresponse()
            assert response.status == 401
            response.read()
        except ConnectionAbortedError:
            pass
        conn.close()
        conn = HTTPConnection("127.0.0.1", port, timeout=2)
        conn.request(
            "POST",
            "/mcp",
            body=json.dumps({"tool": "airborne_pause", "arguments": {}}),
            headers={"Authorization": "Bearer secret-token", "Content-Type": "application/json"},
        )
        response = conn.getresponse()
        assert response.status == 200
        conn.close()
        assert handle_tool(state, "airborne_do", {"text": "scroll down"})["commands"] == []
    finally:
        server.shutdown()
        server.server_close()


def test_vault_refuses_other_domain_and_stays_off_by_default(tmp_path: Path) -> None:
    key = os.urandom(32)
    vault = Vault(key, path=tmp_path / "vault.json", enabled=False)
    try:
        vault.put("mail", "value", app="Mail", domain="example.test")
        raise AssertionError("vault should be off")
    except RuntimeError:
        pass
    vault.enabled = True
    vault.put("mail", "local-only-secret", app="Mail", domain="mail.example.test")
    try:
        vault.type_secret("mail", app="Mail", domain="evil.example.test", approved=True)
        raise AssertionError("domain bind failed")
    except PermissionError:
        pass
    value = vault.type_secret("mail", app="Mail", domain="mail.example.test", approved=True)
    assert value == "local-only-secret"


def test_replay_prints_timing_rows(tmp_path: Path) -> None:
    path = tmp_path / "timing.jsonl"
    TimingLog(path).write("click", observe_ms=2, infer_ms=3, dispatch_ms=1, feedback_ms=4)
    table = replay(path)
    assert "click" in table

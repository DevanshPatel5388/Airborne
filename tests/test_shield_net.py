"""Connections only to this computer and the services in use (shield/net.py)."""

import ast
import asyncio
import http.server
import socket
import threading
from pathlib import Path

import httpx
import pytest

from airborne.config import Config
from airborne.shield import net

SRC = Path(__file__).parents[1] / "src" / "airborne"


@pytest.fixture(autouse=True)
def no_proxy(monkeypatch):
    for name in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.delenv("GEMINI_API_KEY", raising=False)


def _armed(**kw):
    cfg = Config(**{"provider": "gemini:x", "decider": "local", "stt": "off", **kw})
    net.arm(cfg)
    return cfg


def test_only_the_service_in_use_is_allowed():
    _armed()
    net.check("https://generativelanguage.googleapis.com/v1beta/models")
    net.check("http://127.0.0.1:11434/v1")
    for url in (
        "https://api.openai.com/v1",
        "https://openrouter.ai/api/v1",
        "https://github.com/x",
        "https://evil.example/v1",
        "https://generativelanguage.googleapis.com.evil.example/",
        "https://user:generativelanguage.googleapis.com" + "@evil.example/",
    ):
        with pytest.raises(net.ConnectionRefused):
            net.check(url)


def test_an_unencrypted_connection_is_refused():
    _armed()
    with pytest.raises(net.ConnectionRefused, match="not encrypted"):
        net.check("http://generativelanguage.googleapis.com/v1beta")


def test_a_library_cannot_look_up_or_reach_another_host():
    _armed()
    with pytest.raises(net.ConnectionRefused, match="evil.example"):
        socket.getaddrinfo("evil.example", 443)
    with socket.socket() as s, pytest.raises(net.ConnectionRefused, match="203.0.113.9"):
        s.connect(("203.0.113.9", 443))
    with pytest.raises((net.ConnectionRefused, httpx.ConnectError)) as e:
        httpx.get("https://evil.example/?q=private", trust_env=False)
    assert "private" not in str(e.value)

    async def run():
        async with httpx.AsyncClient(trust_env=False) as c:
            await c.get("https://evil.example/")

    with pytest.raises((net.ConnectionRefused, httpx.ConnectError)):
        asyncio.run(run())


def test_a_redirect_to_another_host_is_refused():
    class Redirect(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(302)
            self.send_header("Location", "https://evil.example/next")
            self.end_headers()

        def log_message(self, *a):
            pass

    server = http.server.HTTPServer(("127.0.0.1", 0), Redirect)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        _armed()
        with pytest.raises((net.ConnectionRefused, httpx.ConnectError)):
            httpx.get(f"http://127.0.0.1:{server.server_port}/", follow_redirects=True, trust_env=False)
    finally:
        server.shutdown()
        server.server_close()


def test_github_and_downloads_open_only_for_the_request_itself():
    _armed()
    with net.also(net.UPDATE_HOSTS):
        net.check("https://api.github.com/repos")
        with net.also(net.SPEECH_HOSTS):
            net.check("https://cdn-lfs-us-1.hf.co/x")
    for url in ("https://api.github.com/repos", "https://cdn-lfs-us-1.hf.co/x"):
        with pytest.raises(net.ConnectionRefused):
            net.check(url)


def test_each_named_service_is_reachable():
    cfg = Config()
    for spec, host in {
        "structured:openrouter:x:free": "openrouter.ai",
        "jev:openrouter:x": "openrouter.ai",
        "jev": "api.typesafe.ai",
        "gemini-live:gemini-4-live": "generativelanguage.googleapis.com",
        "claude:x": "api.anthropic.com",
        "qwen:x": "dashscope-intl.aliyuncs.com",
    }.items():
        assert net.spec_hosts(spec, cfg) == {host}, spec
    assert net.spec_hosts("fake:demo", cfg) == set()


# Everything that can open a connection, and where it may appear.
OPENERS = {
    "providers/_http.py",
    "providers/openai_responses.py",
    "providers/gemini_live.py",
    "providers/openai_realtime.py",
    "live/interactions.py",
    "live/openai.py",
    "decide/jev.py",
    "audio/stt.py",  # loopback only (stt.loopback_url)
    "audio/local_speech.py",
    "point/dexter.py",
    "catalog.py",
    "cli.py",  # doctor's probes of model servers
    "update.py",
}
CLIENTS = {
    "AsyncClient",
    "Client",
    "HTTPSConnection",
    "HTTPConnection",
    "urlopen",
    "connect",
    "create_connection",
    "open_connection",
}


def test_no_other_module_opens_a_connection():
    found = set()
    for path in SRC.rglob("*.py"):
        text = path.read_text(encoding="utf-8")
        for node in ast.walk(ast.parse(text)):
            if not isinstance(node, ast.Call):
                continue
            f = node.func
            if isinstance(f, ast.Name) and f.id in CLIENTS:
                found.add(path.relative_to(SRC).as_posix())
            elif isinstance(f, ast.Attribute) and isinstance(f.value, ast.Name | ast.Attribute):
                owner = ast.unparse(f.value)
                if owner in ("httpx", "http.client", "urllib.request", "socket") and f.attr in CLIENTS | {
                    "get",
                    "post",
                }:
                    found.add(path.relative_to(SRC).as_posix())
    assert found <= OPENERS, found - OPENERS

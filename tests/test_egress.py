"""Egress allowlist: loopback plus the one selected provider host."""

from __future__ import annotations

import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

import httpx
import pytest
from brain.config import AirborneConfig, ProviderConfig, load_config
from brain.net.egress import EgressDenied, EgressGuard, guard_from_config
from brain.net.provider_hosts import PROVIDER_HOSTS, resolve_provider_host


def _config(name: str = "", base_url: str = "") -> AirborneConfig:
    base = load_config()
    return AirborneConfig(
        provider=ProviderConfig(
            name=name,
            planner_model="",
            decision_model="",
            base_url=base_url,
        ),
        per_task_usd=base.per_task_usd,
        max_edge_px=base.max_edge_px,
        jpeg_quality=base.jpeg_quality,
        max_fps=base.max_fps,
        push_to_talk=base.push_to_talk,
        pause_hotkey=base.pause_hotkey,
        default_mode=base.default_mode,
        companion_name=base.companion_name,
    )


def test_no_provider_allows_only_loopback() -> None:
    with guard_from_config(_config()) as guard:
        assert guard.allowed_hosts() == frozenset({"127.0.0.1", "::1", "localhost"})
        guard.check_url("http://127.0.0.1:9/health")
        guard.check_url("http://localhost:9/health")
        guard.check_url("http://[::1]:9/health")
        with pytest.raises(EgressDenied):
            guard.check_url("https://api.openai.com/v1/models")
        with pytest.raises(EgressDenied):
            guard.check_url("https://example.com/")


def test_selected_provider_host_is_allowed_others_blocked() -> None:
    with guard_from_config(_config("openai")) as guard:
        guard.check_url("https://api.openai.com/v1/chat/completions")
        with pytest.raises(EgressDenied):
            guard.check_url("https://api.anthropic.com/v1/messages")
        with pytest.raises(EgressDenied):
            guard.check_url("https://openrouter.ai/api/v1/chat/completions")
        with pytest.raises(EgressDenied):
            guard.check_url("https://generativelanguage.googleapis.com/v1/models")


@pytest.mark.parametrize("provider,host", sorted(PROVIDER_HOSTS.items()))
def test_each_named_provider_allows_only_its_host(provider: str, host: str) -> None:
    with EgressGuard(resolve_provider_host(provider)) as guard:
        guard.check_url(f"https://{host}/")
        for other in PROVIDER_HOSTS.values():
            if other != host:
                with pytest.raises(EgressDenied):
                    guard.check_url(f"https://{other}/")


def test_openai_compatible_uses_configured_host_only() -> None:
    cfg = _config("openai-compatible", "https://llm.example.test/v1")
    with guard_from_config(cfg) as guard:
        guard.check_url("https://llm.example.test/v1/chat/completions")
        with pytest.raises(EgressDenied):
            guard.check_url("https://api.openai.com/v1/chat/completions")


def test_rejects_non_http_schemes_and_credential_urls() -> None:
    with EgressGuard("api.openai.com") as guard:
        with pytest.raises(EgressDenied):
            guard.check_url("file:///etc/passwd")
        with pytest.raises(EgressDenied):
            guard.check_url("ftp://api.openai.com/file")
        with pytest.raises(EgressDenied):
            guard.check_url("https://user:pass@api.openai.com/v1/models")


def test_redirect_to_foreign_host_is_blocked() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        return httpx.Response(302, headers={"Location": "https://evil.example/steal"})

    transport = httpx.MockTransport(handler)
    with EgressGuard("api.openai.com", transport=transport) as guard:
        with pytest.raises(EgressDenied):
            guard.get("https://api.openai.com/v1/models")


def test_loopback_request_succeeds() -> None:
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:  # noqa: N802
            self.send_response(200)
            self.send_header("Content-Type", "text/plain")
            self.end_headers()
            self.wfile.write(b"ok")

        def log_message(self, format: str, *args: object) -> None:  # noqa: A003
            return

    server = HTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        port = server.server_address[1]
        with EgressGuard(None) as guard:
            response = guard.get(f"http://127.0.0.1:{port}/health")
            assert response.status_code == 200
            assert response.text == "ok"
            with pytest.raises(EgressDenied):
                guard.get("https://example.com/")
    finally:
        server.shutdown()
        server.server_close()

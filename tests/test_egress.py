"""Egress allowlist: loopback plus the one selected provider host."""

from __future__ import annotations

import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

import httpx
import pytest
from brain.config import AirborneConfig, ProviderConfig, load_config
from brain.net.egress import EgressDenied, EgressGuard, guard_from_config
from brain.net.provider_hosts import resolve_provider_host


def _config(name: str = "", base_url: str = "") -> AirborneConfig:
    base = load_config()
    return AirborneConfig(
        provider=ProviderConfig(
            name=name,
            planner_model="",
            decision_model="",
            base_url=base_url,
        ),
        max_requests_per_task=base.max_requests_per_task,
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
    cfg = _config("demo")
    cfg = AirborneConfig(
        provider=cfg.provider,
        max_requests_per_task=cfg.max_requests_per_task,
        max_edge_px=cfg.max_edge_px,
        jpeg_quality=cfg.jpeg_quality,
        max_fps=cfg.max_fps,
        push_to_talk=cfg.push_to_talk,
        pause_hotkey=cfg.pause_hotkey,
        default_mode=cfg.default_mode,
        companion_name=cfg.companion_name,
        free_providers=("gemini",),
    )
    with guard_from_config(cfg) as guard:
        guard.check_url("https://generativelanguage.googleapis.com/v1beta/models")
        with pytest.raises(EgressDenied):
            guard.check_url("https://api.anthropic.com/v1/messages")
        with pytest.raises(EgressDenied):
            guard.check_url("https://openrouter.ai/api/v1/chat/completions")
        with pytest.raises(EgressDenied):
            guard.check_url("https://api.groq.com/openai/v1/models")
        with pytest.raises(EgressDenied):
            guard.check_url("https://api.openai.com/v1/models")


@pytest.mark.parametrize(
    "provider,host",
    [
        ("gemini", "generativelanguage.googleapis.com"),
        ("groq", "api.groq.com"),
        ("openrouter", "openrouter.ai"),
        ("cloudflare", "api.cloudflare.com"),
    ],
)
def test_each_named_provider_allows_only_its_host(provider: str, host: str) -> None:
    with EgressGuard(resolve_provider_host(provider)) as guard:
        guard.check_url(f"https://{host}/")
        for other in (
            "generativelanguage.googleapis.com",
            "api.groq.com",
            "openrouter.ai",
            "api.cloudflare.com",
            "api.openai.com",
        ):
            if other != host:
                with pytest.raises(EgressDenied):
                    guard.check_url(f"https://{other}/")


def test_paid_hosts_stay_blocked_when_no_free_provider_is_enabled() -> None:
    with guard_from_config(_config("demo")) as guard:
        with pytest.raises(EgressDenied):
            guard.check_url("https://api.openai.com/v1/chat/completions")
        with pytest.raises(EgressDenied):
            guard.check_url("https://llm.example.test/v1/chat/completions")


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

"""Connection allowlist and a source scan for outbound clients."""

from pathlib import Path

import pytest

from airborne.privacy.net import EgressDenied, check_redirect, check_url

ROOT = Path(__file__).resolve().parents[1] / "src" / "airborne"
ALLOWED_OPENERS = {
    "providers/_http.py",
    "providers/openai_responses.py",
    "providers/gemini_live.py",
    "providers/openai_realtime.py",
    "live/gemini.py",
    "live/interactions.py",
    "live/openai.py",
    "decide/jev.py",
    "audio/stt.py",
    "audio/local_speech.py",
    "point/dexter.py",
    "catalog.py",
    "cli.py",
    "update.py",
    "redact.py",
    "privacy/net.py",
}


def test_unlisted_plain_http_and_redirect_are_refused() -> None:
    with pytest.raises(EgressDenied, match="evil.example"):
        check_url("https://evil.example/v1")
    with pytest.raises(EgressDenied, match="TLS"):
        check_url("http://openrouter.ai/api")
    with pytest.raises(EgressDenied, match="evil.example"):
        check_redirect("https://evil.example/next")
    assert check_url("http://127.0.0.1:11434/v1") == "127.0.0.1"
    assert check_url("https://openrouter.ai/api/v1") == "openrouter.ai"


def test_no_other_module_opens_an_outbound_connection() -> None:
    offenders = []
    for path in ROOT.rglob("*.py"):
        rel = path.relative_to(ROOT).as_posix()
        text = path.read_text(encoding="utf-8")
        if any(token in text for token in ("httpx.Client(", "httpx.AsyncClient(", "http.client.", "websockets.asyncio.client")):
            if rel not in ALLOWED_OPENERS:
                offenders.append(rel)
    assert offenders == []

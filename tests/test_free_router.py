"""Free-tier router, cost guard, quota failover, and OpenRouter :free rule."""

from pathlib import Path

import pytest
from brain.config import load_config
from brain.net.egress import EgressGuard
from brain.providers.base import ChatMessage, ChatResult
from brain.providers.free_guard import FreeModelDenied, assert_free_model
from brain.providers.quota import QuotaBook
from brain.providers.router import FreeRouter
from brain.session import Session


class StatusError(Exception):
    """Stand-in for an HTTP error with a response."""

    def __init__(self, status: int, text: str) -> None:
        super().__init__(text)
        self.response = type("Resp", (), {"status_code": status, "text": text})()


class Scripted:
    """Provider double that returns text or raises a status error."""

    def __init__(self, name: str, result: str | Exception) -> None:
        self.name = name
        self.result = result
        self.calls = 0

    def chat(self, messages, images=None, stream=False):
        self.calls += 1
        if isinstance(self.result, Exception):
            raise self.result
        return ChatResult(text=self.result)

    def transcribe(self, audio: bytes) -> str:
        return ""


def _router(clients: dict[str, Scripted], tmp_path: Path) -> FreeRouter:
    return FreeRouter(
        guard=EgressGuard(None),
        keys={name: "k" for name in clients},
        models={
            "gemini": "gemini-2.5-flash",
            "openrouter": "meta-llama/llama-3.2-3b-instruct:free",
            "cloudflare": "@cf/openai/gpt-oss-20b",
            "groq": "openai/gpt-oss-20b",
        },
        quota=QuotaBook(path=tmp_path / "quota.json"),
        clients=clients,
    )


def test_billing_402_disables_provider_and_does_not_retry_paid(tmp_path: Path) -> None:
    gemini = Scripted("gemini", StatusError(402, "payment required"))
    openrouter = Scripted("openrouter", 'say "fallback"\n')
    router = _router({"gemini": gemini, "openrouter": openrouter}, tmp_path)
    result = router.chat([ChatMessage(role="user", content="hi")])
    assert "fallback" in result.text
    assert "gemini" in router.disabled
    again = router.chat([ChatMessage(role="user", content="hi")])
    assert "fallback" in again.text
    assert gemini.calls == 1


def test_429_fails_over_to_the_next_free_provider(tmp_path: Path) -> None:
    gemini = Scripted("gemini", StatusError(429, "rate limit"))
    openrouter = Scripted("openrouter", 'say "still free"\n')
    router = _router({"gemini": gemini, "openrouter": openrouter}, tmp_path)
    result = router.chat([ChatMessage(role="user", content="plan")])
    assert "still free" in result.text
    assert gemini.calls == 1
    assert openrouter.calls == 1


def test_all_providers_exhausted_says_quota_used_up(tmp_path: Path) -> None:
    gemini = Scripted("gemini", StatusError(429, "quota"))
    router = _router({"gemini": gemini}, tmp_path)
    result = router.chat([ChatMessage(role="user", content="plan the page")])
    assert result.text == 'say "Free quota used up for now"'
    session = Session(router)
    commands = session.run("write a poem about rain")
    assert commands == [('say "Free quota used up for now"', "safe")]


def test_non_free_openrouter_model_is_rejected(tmp_path: Path) -> None:
    with pytest.raises(FreeModelDenied):
        assert_free_model("openrouter", "openai/gpt-4o")
    config = tmp_path / "config.toml"
    text = Path("config.toml").read_text(encoding="utf-8")
    config.write_text(
        text.replace(
            'openrouter_planner = "meta-llama/llama-3.2-3b-instruct:free"',
            'openrouter_planner = "openai/gpt-4o"',
        ),
        encoding="utf-8",
    )
    with pytest.raises(ValueError, match=":free"):
        load_config(config)


def test_paid_model_is_refused_before_any_request() -> None:
    with pytest.raises(FreeModelDenied):
        assert_free_model("gemini", "gemini-2.5-pro")
    with pytest.raises(ValueError, match="free"):
        from brain.providers.factory import build_provider

        build_provider(
            name="openai",
            guard=EgressGuard("api.openai.com"),
            api_key="k",
            model="gpt",
        )

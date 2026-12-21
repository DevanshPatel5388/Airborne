"""Provider factory, mock payloads, keystore, wizard, and budget."""

from pathlib import Path

import httpx
import pytest
from brain.budget import Budget
from brain.keystore import MemoryKeyStore, scrub
from brain.net.egress import EgressDenied, EgressGuard
from brain.providers.base import ChatMessage
from brain.providers.factory import build_provider
from brain.providers.mock import MockProvider
from brain.wizard import run_wizard


def test_mock_provider_records_payloads() -> None:
    provider = MockProvider()
    result = provider.chat([ChatMessage(role="user", content="hello")])
    assert "Keshav" in result.text
    assert provider.payloads


def test_paused_mock_receives_nothing() -> None:
    provider = MockProvider()
    provider.paused = True
    with pytest.raises(RuntimeError):
        provider.chat([ChatMessage(role="user", content="secret")])
    assert provider.payloads == []


def test_groq_client_uses_egress_allowlist() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        return httpx.Response(
            200,
            json={
                "choices": [{"message": {"content": "ok"}}],
                "usage": {"prompt_tokens": 3, "completion_tokens": 1},
            },
        )

    guard = EgressGuard("api.groq.com", transport=httpx.MockTransport(handler))
    provider = build_provider(
        name="groq",
        guard=guard,
        api_key="test-key",
        model="openai/gpt-oss-20b",
    )
    result = provider.chat([ChatMessage(role="user", content="hi")])
    assert result.text == "ok"
    blocked = EgressGuard("api.anthropic.com", transport=httpx.MockTransport(handler))
    groq = build_provider(name="groq", guard=blocked, api_key="k", model="openai/gpt-oss-20b")
    with pytest.raises(EgressDenied):
        groq.chat([ChatMessage(role="user", content="hi")])
    guard.close()
    blocked.close()


def test_wizard_stores_key_in_memory_not_config(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    store = MemoryKeyStore()
    hidden = "wizard-" + ("x" * 20)
    path = run_wizard(
        provider="gemini",
        planner_model="gemini-2.5-flash",
        decision_model="gemini-2.5-flash",
        api_key=hidden,
        keystore=store,
        interactive=False,
        confirm_free_plan=True,
    )
    text = path.read_text(encoding="utf-8")
    assert hidden not in text
    assert store.get() == hidden
    assert scrub("token " + hidden, store.get()) == "token [REDACTED]"


def test_budget_stops_at_cap() -> None:
    budget = Budget(max_requests=1)
    budget.add(input_tokens=8, output_tokens=2, lane="planner")
    assert budget.exceeded()
    assert budget.snapshot()["requests"] == 1
    assert budget.snapshot()["max_requests"] == 1

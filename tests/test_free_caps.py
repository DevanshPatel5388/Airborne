"""Billing confirmations, 90% free caps, stale models, and vision refusals."""

from pathlib import Path

import pytest
from brain.billing import confirm_free, is_confirmed
from brain.config import load_config
from brain.keystore import MemoryKeyStore
from brain.net.egress import EgressGuard
from brain.providers.base import ChatMessage, ChatResult
from brain.providers.factory import build_provider
from brain.providers.models import review_configured_models
from brain.providers.quota import QuotaBook
from brain.providers.router import FreeRouter
from brain.wizard import run_wizard


class Scripted:
    """Provider double that records image payloads."""

    def __init__(self, name: str) -> None:
        self.name = name
        self.calls = 0
        self.images: list[bytes] = []

    def chat(self, messages, images=None, stream=False):
        self.calls += 1
        self.images = list(images or [])
        return ChatResult(text='say "ok"\n')

    def transcribe(self, audio: bytes) -> str:
        return ""


def test_wizard_requires_free_plan_confirmation(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    with pytest.raises(ValueError, match="free plan"):
        run_wizard(
            provider="gemini",
            planner_model="gemini-2.5-flash",
            decision_model="gemini-2.5-flash",
            api_key="k" * 12,
            keystore=MemoryKeyStore(),
            interactive=False,
        )
    confirm_free("gemini")
    assert is_confirmed("gemini")


def test_quota_stops_at_ninety_percent(tmp_path: Path) -> None:
    book = QuotaBook(path=tmp_path / "quota.json", limits={"gemini": (10, 10)})
    for _ in range(9):
        assert book.available("gemini")
        book.record("gemini")
    assert not book.available("gemini")
    restarted = QuotaBook(path=tmp_path / "quota.json", limits={"gemini": (10, 10)})
    assert not restarted.available("gemini")


def test_text_only_model_refuses_images() -> None:
    provider = build_provider(
        name="groq",
        guard=EgressGuard("api.groq.com"),
        api_key="k",
        model="openai/gpt-oss-20b",
    )
    with pytest.raises(RuntimeError, match="text-only"):
        provider.chat([ChatMessage(role="user", content="look")], images=[b"png"])


def test_router_does_not_send_images_to_text_only_planner(tmp_path: Path) -> None:
    groq = Scripted("groq")
    gemini = Scripted("gemini")
    router = FreeRouter(
        guard=EgressGuard(None),
        keys={"gemini": "k"},
        models={"gemini": "gemini-2.5-flash"},
        quota=QuotaBook(path=tmp_path / "quota.json"),
        clients={"gemini": gemini},
        vision={"gemini": False},
    )
    result = router.chat([ChatMessage(role="user", content="plan")], images=[b"png"])
    assert gemini.calls == 0
    assert "quota" in result.text.lower() or "Free quota" in result.text
    del groq


def test_refresh_flags_missing_configured_model() -> None:
    config = load_config()
    review = review_configured_models(
        config,
        {"openrouter": ["google/gemma-4-31b-it:free"]},
    )
    assert any(line.startswith("STALE openrouter") for line in review.lines)
    assert review.replacements["openrouter"] == "google/gemma-4-31b-it:free"

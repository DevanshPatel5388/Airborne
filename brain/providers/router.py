"""Free-tier router with automatic failover. Never calls a paid model."""

from __future__ import annotations

from collections.abc import Iterator

from brain.net.egress import EgressGuard
from brain.providers.base import ChatMessage, ChatResult, Provider
from brain.providers.cloudflare_client import CloudflareProvider
from brain.providers.factory import build_provider
from brain.providers.free_guard import (
    BillingDenied,
    assert_free_model,
    billing_error,
    model_has_vision,
    quota_error,
)
from brain.providers.http import collect_stream
from brain.providers.quota import QuotaBook

PLANNER_ORDER = ("gemini", "openrouter", "cloudflare")
DECISION_ORDER = ("groq", "openrouter", "cloudflare")
QUOTA_MESSAGE = 'say "Free quota used up for now"'


class FreeRouter:
    """Route planner and decision calls across enabled free providers."""

    name = "router"

    def __init__(
        self,
        *,
        guard: EgressGuard,
        keys: dict[str, str],
        models: dict[str, str],
        decision_models: dict[str, str] | None = None,
        account_id: str = "",
        quota: QuotaBook | None = None,
        extra_models: dict[str, frozenset[str]] | None = None,
        clients: dict[str, Provider] | None = None,
        vision: dict[str, bool] | None = None,
    ) -> None:
        self.guard = guard
        self.keys = keys
        self.models = models
        self.decision_models = decision_models or models
        self.account_id = account_id
        self.quota = quota or QuotaBook()
        self.extra_models = extra_models or {}
        self.clients = clients or {}
        self.disabled: dict[str, str] = {}
        self.notices: list[str] = []
        self.quota_exhausted = False
        self.paused = False
        self.vision = vision or {}

    def chat(
        self,
        messages: list[ChatMessage],
        images: list[bytes] | None = None,
        stream: bool = False,
    ) -> ChatResult | Iterator[str]:
        """Send a planner request, failing over on free-quota errors."""

        return self._route(PLANNER_ORDER, messages, images, stream, self.models)

    def decide(
        self,
        messages: list[ChatMessage],
        stream: bool = False,
    ) -> ChatResult | Iterator[str]:
        """Send a text-only decision request on the fast free lane."""

        return self._route(DECISION_ORDER, messages, None, stream, self.decision_models)

    def transcribe(self, audio: bytes) -> str:
        """Transcribe with free Groq Whisper. Callers must keep the toggle off by default."""

        name = "groq"
        if name in self.disabled or name not in self.keys or not self.quota.available(name):
            return ""
        model = "whisper-large-v3-turbo"
        assert_free_model(name, model, extra=self.extra_models.get(name))
        client = self._client(name, self.decision_models.get(name, model))
        self.quota.record(name)
        return client.transcribe(audio)

    def _route(
        self,
        order: tuple[str, ...],
        messages: list[ChatMessage],
        images: list[bytes] | None,
        stream: bool,
        models: dict[str, str],
    ) -> ChatResult | Iterator[str]:
        if self.paused:
            raise RuntimeError("provider called while paused")
        for name in order:
            if name in self.disabled or name not in self.keys:
                continue
            if not self.quota.available(name):
                continue
            model = models.get(name, "")
            if images and not self._vision_ok(name, model):
                self.notices.append(f"{name} model {model} is text-only; images were refused")
                continue
            try:
                assert_free_model(name, model, extra=self.extra_models.get(name))
                client = self._client(name, model)
                self.quota.record(name)
                result = client.chat(messages, images=images, stream=stream)
            except BillingDenied as exc:
                self._disable(name, str(exc))
                continue
            except Exception as exc:
                response = getattr(exc, "response", None)
                status = int(getattr(response, "status_code", 0) or 0)
                body = str(getattr(response, "text", "") or exc)
                if billing_error(status, body):
                    self._disable(name, f"{name} asked for payment and was disabled")
                    continue
                if quota_error(status, body):
                    self.quota.exhaust(name)
                    self.notices.append(f"{name} free quota hit; trying the next provider")
                    continue
                raise
            self.quota_exhausted = False
            return result
        self.quota_exhausted = True
        text = QUOTA_MESSAGE
        if stream:
            return iter([text + "\n"])
        return ChatResult(text=text)

    def _client(self, name: str, model: str) -> Provider:
        if name in self.clients:
            return self.clients[name]
        if name == "cloudflare":
            client: Provider = CloudflareProvider(
                guard=self.guard,
                api_key=self.keys[name],
                model=model,
                account_id=self.account_id,
            )
        else:
            client = build_provider(
                name=name,
                guard=self.guard,
                api_key=self.keys[name],
                model=model,
                base_url="https://api.groq.com/openai/v1" if name == "groq" else "",
            )
        self.clients[name] = client
        return client

    def _vision_ok(self, name: str, model: str) -> bool:
        if name in self.vision:
            return bool(self.vision[name])
        return model_has_vision(name, model)

    def _disable(self, name: str, reason: str) -> None:
        self.disabled[name] = reason
        self.notices.append(reason)


def collect_router_text(result: ChatResult | Iterator[str]) -> str:
    """Return plain text from a router result."""

    if isinstance(result, ChatResult):
        return result.text
    return collect_stream(result).text

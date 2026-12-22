"""One allowlist for every outbound connection."""

from __future__ import annotations

from urllib.parse import urlsplit

LOOPBACK = {"127.0.0.1", "localhost", "::1"}
AI_HOSTS = {
    "api.openai.com",
    "api.anthropic.com",
    "generativelanguage.googleapis.com",
    "openrouter.ai",
    "api.deepseek.com",
    "ai-gateway.vercel.sh",
    "api.typesafe.ai",
    "dashscope-intl.aliyuncs.com",
}
GITHUB_HOSTS = {
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
}
DOWNLOAD_HOSTS = {"huggingface.co"}


class EgressDenied(PermissionError):
    """A refused connection. The message names the host, never the request."""


def check_url(url: str, *, purpose: str = "ai") -> str:
    """Return the host if this URL is allowed for ``purpose``."""

    parts = urlsplit(url)
    host = (parts.hostname or "").lower()
    if not host:
        raise EgressDenied("refused a connection with no host")
    loopback = host in LOOPBACK
    if parts.scheme not in {"http", "https", "ws", "wss"}:
        raise EgressDenied(f"refused {host}: scheme is not allowed")
    if not loopback and parts.scheme not in {"https", "wss"}:
        raise EgressDenied(f"refused {host}: TLS is required")
    allowed = set(LOOPBACK)
    if purpose == "ai":
        allowed |= AI_HOSTS
    elif purpose == "update":
        allowed |= GITHUB_HOSTS
    elif purpose == "download":
        allowed |= DOWNLOAD_HOSTS | AI_HOSTS
    if host not in allowed:
        raise EgressDenied(f"refused {host}: not on the allowlist")
    return host


def check_redirect(url: str, *, purpose: str = "ai") -> str:
    """Check a redirect target with the same rules as the original request."""

    return check_url(url, purpose=purpose)

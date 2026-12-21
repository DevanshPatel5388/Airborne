"""Single choke point for outbound HTTP.

Every request leaves through this module. The allowlist is loopback plus the
host of the one provider selected in config.toml. Redirects to any other host
are refused. Environment proxies are ignored so traffic cannot be diverted.
"""

from __future__ import annotations

import logging
from collections.abc import Iterator
from contextlib import contextmanager
from typing import Any
from urllib.parse import urljoin, urlparse

import httpx

from brain.config import AirborneConfig, load_config
from brain.net.provider_hosts import LOOPBACK_HOSTS, normalize_host, resolve_enabled_hosts

logger = logging.getLogger("airborne.egress")

ALLOWED_SCHEMES = frozenset({"http", "https"})


class EgressDenied(PermissionError):
    """Raised when a URL is outside the loopback + selected-provider allowlist."""


class EgressGuard:
    """Allowlist checker and HTTP client for one Airborne session."""

    def __init__(
        self,
        provider_host: str | None = None,
        *,
        provider_hosts: list[str] | tuple[str, ...] | frozenset[str] | None = None,
        timeout: float = 30.0,
        transport: httpx.BaseTransport | None = None,
    ) -> None:
        """Create a guard.

        Args:
            provider_host: Hostname of one selected provider, or None if unset.
            provider_hosts: Hosts of every enabled free provider.
            timeout: HTTP timeout in seconds.
            transport: Optional httpx transport, used by tests.
        """

        hosts = {normalize_host(item) for item in (provider_hosts or ()) if item}
        if provider_host:
            hosts.add(normalize_host(provider_host))
        self.provider_hosts = frozenset(hosts)
        self.provider_host = next(iter(self.provider_hosts), None)
        self._timeout = timeout
        self._transport = transport
        self._client = httpx.Client(
            timeout=timeout,
            follow_redirects=False,
            trust_env=False,
            transport=transport,
        )

    def close(self) -> None:
        """Close the underlying HTTP client."""

        self._client.close()

    def reopen(self) -> None:
        """Open a fresh client after pause cancelled an in-flight request."""

        self._client = httpx.Client(
            timeout=self._timeout,
            follow_redirects=False,
            trust_env=False,
            transport=self._transport,
        )

    def __enter__(self) -> EgressGuard:
        return self

    def __exit__(self, *args: object) -> None:
        self.close()

    def allowed_hosts(self) -> frozenset[str]:
        """Return the hosts this session may contact."""

        hosts = set(LOOPBACK_HOSTS)
        hosts.update(self.provider_hosts)
        return frozenset(hosts)

    def check_url(self, url: str) -> str:
        """Validate a URL against the allowlist.

        Args:
            url: Absolute URL.

        Returns:
            The normalized hostname.

        Raises:
            EgressDenied: If the scheme or host is not allowed.
        """

        parsed = urlparse(url)
        if parsed.scheme not in ALLOWED_SCHEMES:
            self._deny(url, f"scheme {parsed.scheme!r} is not allowed")
        host = normalize_host(parsed.hostname)
        if not host:
            self._deny(url, "URL has no hostname")
        if host not in self.allowed_hosts():
            self._deny(url, f"host {host!r} is not on the allowlist")
        if parsed.username or parsed.password:
            self._deny(url, "URLs with embedded credentials are not allowed")
        return host

    def request(self, method: str, url: str, **kwargs: Any) -> httpx.Response:
        """Send one HTTP request after the allowlist check.

        Redirect responses are inspected. A Location that leaves the allowlist
        is blocked and the redirect is not followed.

        Args:
            method: HTTP method.
            url: Absolute URL.
            **kwargs: Passed through to httpx.Client.request.

        Returns:
            The httpx response.

        Raises:
            EgressDenied: If the URL or a redirect target is not allowed.
        """

        self.check_url(url)
        response = self._client.request(method, url, **kwargs)
        if response.is_redirect:
            location = response.headers.get("location")
            if location:
                target = urljoin(url, location)
                self.check_url(target)
        return response

    def get(self, url: str, **kwargs: Any) -> httpx.Response:
        """GET a URL through the allowlist."""

        return self.request("GET", url, **kwargs)

    def post(self, url: str, **kwargs: Any) -> httpx.Response:
        """POST a URL through the allowlist."""

        return self.request("POST", url, **kwargs)

    @contextmanager
    def stream(self, method: str, url: str, **kwargs: Any) -> Iterator[httpx.Response]:
        """Stream a response after the allowlist check."""

        self.check_url(url)
        with self._client.stream(method, url, **kwargs) as response:
            if response.is_redirect:
                location = response.headers.get("location")
                if location:
                    self.check_url(urljoin(url, location))
            yield response

    def _deny(self, url: str, reason: str) -> None:
        parsed = urlparse(url)
        host = normalize_host(parsed.hostname) or "<none>"
        logger.warning("egress blocked host=%s path=%s reason=%s", host, parsed.path, reason)
        raise EgressDenied(f"Blocked network destination ({reason})")


def guard_from_config(
    config: AirborneConfig | None = None,
    *,
    transport: httpx.BaseTransport | None = None,
) -> EgressGuard:
    """Build an EgressGuard from config.toml.

    Args:
        config: Parsed config. Loaded from disk when omitted.
        transport: Optional httpx transport for tests.

    Returns:
        A guard whose allowlist is loopback plus the selected provider host.
    """

    cfg = config or load_config()
    hosts = resolve_enabled_hosts(cfg.free_providers)
    return EgressGuard(provider_hosts=hosts, transport=transport)

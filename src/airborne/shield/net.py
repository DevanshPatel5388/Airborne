"""Connections only to this computer and the services the user configured.

Two layers. `check` runs where a client is opened, with the full URL: the host
must be allowed and the connection encrypted. Under it, an audit hook watches
every host name this process looks up and every address it connects to, so a
library, a redirect or code added later cannot reach another host either.

Nothing is enforced until `arm` runs (shield.harden, for every command that
starts a brain); code and tests that use a module on their own are not
affected. A refusal names the host and never the request.
"""

from __future__ import annotations

import errno
import ipaddress
import socket
import sys
from collections.abc import Iterator
from contextlib import contextmanager
from urllib.parse import urlsplit

from ..config import Config, _is_loopback, split_spec

UPDATE_HOSTS = frozenset(
    {"github.com", "api.github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"}
)
MODEL_LIST_HOSTS = frozenset({"openrouter.ai", "ai-gateway.vercel.sh"})
# Hugging Face redirects a file to one of its own download hosts.
SPEECH_HOSTS = frozenset({"huggingface.co", ".huggingface.co", ".hf.co"})

# Names a spec can start with -> the vendor whose base URL it uses.
ALIASES = {
    "google": "gemini",
    "gemini-live": "gemini",
    "gemini-duplex": "gemini",
    "gemini-decision": "gemini",
    "gemini-computer-use": "gemini",
    "claude": "anthropic",
    "openai-responses": "openai",
    "openai-realtime": "openai",
    "openai-decisions": "openai",
    "decisions": "openai",
    "realtime": "openai",
    "jev": "typesafe",
    "qwen": "dashscope",
    "qwen-omni": "dashscope",
}
# Vendors whose address is not in config.DEFAULT_BASE_URLS.
FIXED = {"typesafe": "https://api.typesafe.ai/v1", "dashscope": "https://dashscope-intl.aliyuncs.com"}

_allowed: set[str] | None = None  # None: not armed
_extra: list[frozenset[str]] = []  # `also`, one entry per request under way
_addresses: set[str] = set()  # what allowed names resolved to
_hooked = False


class ConnectionRefused(PermissionError):
    """Airborne refused to connect to this host."""

    def __init__(self, message: str):
        super().__init__(errno.EACCES, message)

    def __str__(self) -> str:
        return self.strerror


def _host(url: str) -> str:
    return (urlsplit(url if "://" in url else f"//{url}").hostname or "").lower().rstrip(".")


def allowed(host: str) -> bool:
    host = host.strip("[]").lower().rstrip(".")
    if _allowed is None or _is_loopback(host):
        return True
    names = _allowed.union(*_extra)
    return host in names or any(a.startswith(".") and host.endswith(a) for a in names)


def refuse(host: str) -> ConnectionRefused:
    return ConnectionRefused(f"Airborne refused to connect to {host}: it is not a service you set up")


def check(url: str) -> None:
    """Raise unless `url` may be opened."""
    if _allowed is None:
        return
    host = _host(url)
    if not host or not allowed(host):
        raise refuse(host or "an address with no host")
    if urlsplit(url).scheme not in ("https", "wss") and not _is_loopback(host) and host not in _cleartext:
        raise ConnectionRefused(f"Airborne refused to connect to {host}: the connection is not encrypted")


_cleartext: set[str] = set()


def spec_hosts(spec: str, cfg: Config) -> set[str]:
    """The hosts a provider, decider, speech or pointer spec talks to."""
    vendor, rest = split_spec(spec or "")
    if vendor == "structured" or vendor == "jev" and rest.startswith("openrouter"):
        return spec_hosts(rest, cfg)
    if vendor in ("dexter", "auto", ""):
        return {_host(rest)} - {""} if "://" in rest else set()
    vendor = ALIASES.get(vendor, vendor)
    # Unchecked: a bad address is reported where it is used, not here.
    url = cfg.base_url_unchecked(vendor) or FIXED.get(vendor, "")
    return {_host(url)} - {""}


def _live_in_use(cfg: Config) -> bool:
    vendor = ALIASES.get(split_spec(cfg.live_provider or "")[0], "")
    return "live_provider" in cfg.named or bool(vendor and cfg.api_key(vendor))


def service_hosts(cfg: Config) -> set[str]:
    specs = [cfg.provider, cfg.decider, cfg.stt, getattr(cfg, "grounder", "") or "", cfg.pointer or ""]
    specs += [s for s in (*cfg.allowed_providers, *cfg.allowed_deciders) if s.strip() != "*"]
    if _live_in_use(cfg):
        specs.append(cfg.live_provider)
    hosts = set().union(*(spec_hosts(s, cfg) for s in specs))
    if cfg.pointer and cfg.dexter_url:
        hosts.add(_host(cfg.dexter_url))
        if cfg.dexter_allow_cleartext:
            _cleartext.add(_host(cfg.dexter_url))
    return {h for h in hosts if h and not _is_loopback(h)}


def proxy_hosts() -> set[str]:
    """The system proxy, when one is set: the connection goes to it and it
    passes the encrypted traffic on, so it must be reachable."""
    import urllib.request

    try:
        return {_host(u) for k, u in urllib.request.getproxies().items() if k != "no"} - {""}
    except Exception:
        return set()


def arm(cfg: Config) -> None:
    global _allowed
    _cleartext.clear()
    _addresses.clear()
    _allowed = service_hosts(cfg) | proxy_hosts()
    _install()


def armed() -> bool:
    return _allowed is not None


def disarm() -> None:
    global _allowed
    _allowed = None
    _addresses.clear()
    _cleartext.clear()


@contextmanager
def also(hosts: frozenset[str]) -> Iterator[None]:
    """Allow `hosts` while the user's own request for them runs (an update
    check, the model list, a speech model download)."""
    _extra.append(hosts)
    try:
        yield
    finally:
        _extra.remove(hosts)


def _literal(host: str) -> str | None:
    try:
        return str(ipaddress.ip_address(host.split("%")[0].strip("[]")))
    except ValueError:
        return None


def _audit(event: str, args: tuple) -> None:
    if _allowed is None or event not in ("socket.getaddrinfo", "socket.gethostbyname", "socket.connect"):
        return
    if event == "socket.connect":
        address = args[1]
        if not isinstance(address, tuple) or not address or not isinstance(address[0], str):
            return  # a Unix socket or pipe: this computer
        host = address[0]
        ip = _literal(host)
        if ip is not None and (ip in _addresses or _is_loopback(ip) or ip in ("0.0.0.0", "::")):
            return
    else:
        host = args[0]
        if host is None:
            return
        host = host.decode("idna") if isinstance(host, bytes) else str(host)
        if _literal(host) in ("0.0.0.0", "::") or _literal(host) in _addresses:
            return
    if host and not allowed(host):
        raise refuse(host)


def _install() -> None:
    """Once per process: an audit hook cannot be removed, so it stays and does
    nothing while disarmed. The wrapper notes which addresses the allowed
    names have, because a connect sees the address only."""
    global _hooked
    if _hooked:
        return
    _hooked = True
    resolve = socket.getaddrinfo

    def getaddrinfo(*args, **kw):
        found = resolve(*args, **kw)
        if _allowed is not None:
            _addresses.update(str(r[4][0]).split("%")[0] for r in found)
        return found

    socket.getaddrinfo = getaddrinfo
    sys.addaudithook(_audit)

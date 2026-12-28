"""URL rules for open. No DNS, network calls or application lookup."""

from __future__ import annotations

import re
from urllib.parse import unquote, urlsplit

from .tlds import TLDS

SCHEME = re.compile(r"^[a-zA-Z][a-zA-Z0-9+.-]*:")
# Never infer a web address from an absolute path or an application suffix.
_DOMAIN = re.compile(r"(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}", re.I | re.ASCII)
REFUSED = "open_scheme_refused: use an HTTP or HTTPS link or a mailto draft"
INVALID = "open_invalid_url: check the address and encode spaces as %20"


def instant_link(name: str) -> str | None:
    """Recognize explicit schemes even when invalid, so the planner never retries them.

    A bare name becomes an https link only when it parses as a host whose
    top-level domain is real (IANA root zone): "budget.csv" or "Notes" stay
    names for the client to resolve as an app or folder.
    """
    host = re.split(r"[/#?]", name, maxsplit=1)[0]
    domain, _, port = host.partition(":")
    # Preserve bundle identifiers and common local names such as Notes.app.
    local = domain.lower().startswith(("com.", "org.", "net.", "io.")) and domain.count(".") >= 2
    local |= domain.lower().endswith((".app", ".exe", ".txt", ".md", ".pdf", ".docx", ".xlsx"))
    real = domain.rpartition(".")[2].lower() in TLDS
    if not local and real and _DOMAIN.fullmatch(domain) and (not port or port.isdecimal()):
        return "https://" + name
    if SCHEME.match(name):
        return name
    return None


def link_error(name: str) -> str | None:
    """Plain app and folder names are resolved by the client as before."""
    name = name.strip()
    if not SCHEME.match(name):
        return None
    if name.partition(":")[0].lower() not in {"http", "https", "mailto"}:
        return REFUSED
    if re.search(r'[\s\\"<>]|%(?![0-9a-fA-F]{2})', name) or not unquote(name).isprintable():
        return INVALID
    try:
        url = urlsplit(name)
        if url.scheme == "mailto":
            # Only ordinary draft fields. Never allow arbitrary mail-client options.
            if name[7:].startswith("//") or "#" in name or not re.fullmatch(r"[^@/:,;?&%]+@[\w.-]+", url.path):
                return INVALID
            if url.query and any(
                field.partition("=")[0].lower() not in {"subject", "body"} or "=" not in field
                for field in url.query.split("&")
            ):
                return INVALID
        elif not url.hostname or "@" in url.netloc or "%" in url.netloc or url.port == 0 or url.netloc.endswith(":"):
            return INVALID
    except ValueError:
        return INVALID
    return None


# Search and reference sites: what a link sends there goes to that site, not
# to whoever wrote the page the model read. Exact hosts only.
KNOWN_HOSTS = frozenset(
    {
        "google.com",
        "www.google.com",
        "maps.google.com",
        "duckduckgo.com",
        "www.bing.com",
        "bing.com",
        "search.brave.com",
        "www.youtube.com",
        "youtube.com",
        "wikipedia.org",
        "en.wikipedia.org",
    }
)
# Second-level labels of two-part public suffixes (example.co.uk).
_SUFFIX_SECOND = frozenset({"co", "com", "org", "net", "ac", "gov", "edu"})


def _front_page(url) -> bool:
    """Only a site's front page: no path, query, fragment or port, and a host
    that is a plain site name (`example.com`, `www.example.com`,
    `example.co.uk`). A longer host can carry data in its labels
    (`123456.evil.example`), so it does not count."""
    if url.path not in ("", "/") or url.query or url.fragment or url.port is not None:
        return False
    labels = (url.hostname or "").split(".")
    if labels and labels[0] == "www":
        labels = labels[1:]
    if len(labels) == 3 and labels[1] in _SUFFIX_SECOND and len(labels[2]) == 2:
        labels = labels[1:]
    return len(labels) == 2 and all(len(part) <= 30 for part in labels)


def _named(host: str, request: str) -> bool:
    """The user's own words name this host, in full (`github.com`, with or
    without www), not as part of a longer name (`github.com.evil.io`,
    `notgithub.com`)."""
    host = host.removeprefix("www.")
    return bool(host and re.search(rf"(?<![\w.-]){re.escape(host)}(?![\w-]|\.[\w-])", request, re.I))


def link_asks(name: str, request: str = "") -> str:
    """Why opening this link asks first, or "" (also for app and folder
    names, and mailto drafts, which send nothing by themselves).

    A link can carry what the model read on screen to any server, in its
    query, its path or its host name. It runs without asking only when it
    opens a site's front page, goes to a search or reference site
    (KNOWN_HOSTS), or goes to a host the user's request names. A link the
    private-data filter would change always asks."""
    name = name.strip()
    if not SCHEME.match(name) or name.partition(":")[0].lower() not in ("http", "https"):
        return ""
    try:
        url = urlsplit(name)
        host = (url.hostname or "").lower()
        port = url.port  # raises on a bad port
    except ValueError:
        return "opens a link that cannot be read"
    from .shield.text import has_private

    if has_private(unquote(name)) or has_private(unquote(name.replace("+", " "))):
        return f"opens a link to {host} that contains what looks like private data"
    if host in KNOWN_HOSTS and port is None:
        return ""
    if _named(host, request) or _front_page(url):
        return ""
    return f"opens a link to {host}, a site your request did not name, and a link can carry data out"

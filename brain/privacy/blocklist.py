"""Load and match the editable sensitive-app and site blocklist."""

from __future__ import annotations

import tomllib
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import urlparse

from brain.privacy.types import WindowInfo

DEFAULT_BLOCKLIST_PATH = Path(__file__).resolve().parent / "blocklist.toml"


@dataclass(frozen=True)
class Blocklist:
    """Case-insensitive apps, keywords, and domains."""

    apps: tuple[str, ...]
    keywords: tuple[str, ...]
    domains: tuple[str, ...]


def load_blocklist(path: Path | None = None) -> Blocklist:
    """Read the blocklist TOML file.

    Args:
        path: Optional override. Defaults to the packaged blocklist.

    Returns:
        A frozen blocklist.
    """

    blocklist_path = path or DEFAULT_BLOCKLIST_PATH
    with blocklist_path.open("rb") as handle:
        raw = tomllib.load(handle)
    return Blocklist(
        apps=tuple(str(item) for item in raw.get("apps", [])),
        keywords=tuple(str(item) for item in raw.get("keywords", [])),
        domains=tuple(str(item).lower() for item in raw.get("domains", [])),
    )


def _haystack(*parts: str) -> str:
    return " ".join(part for part in parts if part).lower()


def _domain_of(url: str) -> str:
    if not url:
        return ""
    candidate = url if "://" in url else url
    if "://" not in candidate:
        return candidate.split("/")[0].lower().rstrip(".")
    parsed = urlparse(candidate)
    return (parsed.hostname or "").lower().rstrip(".")


def matches_blocklist(
    blocklist: Blocklist,
    *,
    window_title: str = "",
    app_name: str = "",
    url: str = "",
) -> bool:
    """Return True if the focused surface matches the blocklist."""

    blob = _haystack(window_title, app_name, url)
    for app in blocklist.apps:
        if app.lower() in blob:
            return True
    for keyword in blocklist.keywords:
        if keyword.lower() in blob:
            return True
    domain = _domain_of(url)
    for blocked in blocklist.domains:
        if domain == blocked or domain.endswith("." + blocked):
            return True
        if blocked in blob:
            return True
    return False


def any_window_blocked(blocklist: Blocklist, windows: list[WindowInfo]) -> bool:
    """Return True if any visible or focused window matches the blocklist."""

    for window in windows:
        if matches_blocklist(
            blocklist,
            window_title=window.title,
            app_name=window.app_name,
            url=window.url,
        ):
            return True
    return False

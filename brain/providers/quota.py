"""Track free-tier request counts in a local file."""

from __future__ import annotations

import json
import time
from dataclasses import dataclass
from pathlib import Path

from brain.paths import data_dir

DEFAULT_LIMITS: dict[str, tuple[int, int]] = {
    "gemini": (10, 500),
    "groq": (30, 1000),
    "openrouter": (20, 200),
    "cloudflare": (50, 1000),
}


@dataclass
class QuotaSnapshot:
    """Remaining free requests for one provider."""

    provider: str
    minute_left: int
    day_left: int


class QuotaBook:
    """Per-provider requests per minute and per day."""

    def __init__(
        self,
        path: Path | None = None,
        limits: dict[str, tuple[int, int]] | None = None,
    ) -> None:
        self.path = path or (data_dir() / "quota.json")
        self.limits = limits or dict(DEFAULT_LIMITS)

    def remaining(self, provider: str) -> QuotaSnapshot:
        """Return remaining free requests for ``provider``."""

        minute_limit, day_limit = self.limits.get(provider, (10, 100))
        row = self._row(provider)
        return QuotaSnapshot(
            provider,
            max(0, minute_limit - int(row["minute_count"])),
            max(0, day_limit - int(row["day_count"])),
        )

    def available(self, provider: str) -> bool:
        """Return True if this provider still has free requests."""

        snap = self.remaining(provider)
        return snap.minute_left > 0 and snap.day_left > 0

    def record(self, provider: str) -> None:
        """Count one free request."""

        data = self._load()
        row = self._row(provider, data)
        row["minute_count"] = int(row["minute_count"]) + 1
        row["day_count"] = int(row["day_count"]) + 1
        data[provider] = row
        self._save(data)

    def exhaust(self, provider: str) -> None:
        """Mark the provider as out of free quota for the rest of the day."""

        data = self._load()
        row = self._row(provider, data)
        _minute, day_limit = self.limits.get(provider, (10, 100))
        row["day_count"] = day_limit
        row["minute_count"] = self.limits.get(provider, (10, 100))[0]
        data[provider] = row
        self._save(data)

    def _row(
        self,
        provider: str,
        data: dict[str, dict[str, object]] | None = None,
    ) -> dict[str, object]:
        blob = data if data is not None else self._load()
        now = time.time()
        minute = int(now // 60)
        day = time.strftime("%Y-%m-%d", time.gmtime(now))
        row = dict(blob.get(provider) or {})
        if int(row.get("minute") or 0) != minute:
            row["minute"] = minute
            row["minute_count"] = 0
        if str(row.get("day") or "") != day:
            row["day"] = day
            row["day_count"] = 0
        row.setdefault("minute_count", 0)
        row.setdefault("day_count", 0)
        return row

    def _load(self) -> dict[str, dict[str, object]]:
        if not self.path.exists():
            return {}
        try:
            raw = json.loads(self.path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            return {}
        if not isinstance(raw, dict):
            return {}
        return {str(key): dict(value) for key, value in raw.items() if isinstance(value, dict)}

    def _save(self, data: dict[str, dict[str, object]]) -> None:
        self.path.write_text(json.dumps(data), encoding="utf-8")

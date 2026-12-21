"""Local What-was-sent audit log. Payloads are stored after redaction."""

from __future__ import annotations

import json
import time
from pathlib import Path

from brain.paths import sent_log_path
from brain.privacy.text import redact_text


class AuditLog:
    """Append-only local record of provider payloads."""

    def __init__(self, path: Path | None = None) -> None:
        self.path = path or sent_log_path()
        self.bytes_sent = 0

    def record(self, kind: str, payload: str, image_bytes: int = 0) -> None:
        """Write one redacted payload and bump the byte counter."""

        clean, _kinds = redact_text(payload)
        entry = {
            "ts": time.time(),
            "kind": kind,
            "payload": clean,
            "image_bytes": image_bytes,
        }
        line = json.dumps(entry, ensure_ascii=True)
        self.path.parent.mkdir(parents=True, exist_ok=True)
        from brain.log_rotate import rotate_if_needed

        rotate_if_needed(self.path)
        with self.path.open("a", encoding="utf-8") as handle:
            handle.write(line + "\n")
        self.bytes_sent += len(clean.encode("utf-8")) + image_bytes

    def read(self) -> list[dict[str, object]]:
        if not self.path.exists():
            return []
        rows = []
        for line in self.path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                rows.append(json.loads(line))
        return rows

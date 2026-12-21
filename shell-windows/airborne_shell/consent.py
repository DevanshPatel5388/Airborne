"""First-run consent before any screen frame is captured."""

from __future__ import annotations

from brain.paths import data_dir


def consent_path():
    return data_dir() / "client-consent.txt"


def has_consent() -> bool:
    return consent_path().exists()


def grant_consent() -> None:
    consent_path().write_text("accepted", encoding="utf-8")

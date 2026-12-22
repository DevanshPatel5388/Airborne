"""Shared privacy cases for the Python hide rules."""

import json
from pathlib import Path

from airborne.privacy.text import hide_text, task_has_private_data

CASES = json.loads(
    (Path(__file__).resolve().parents[1] / "src/airborne/privacy/cases.json").read_text(encoding="utf-8")
)


def test_sensitive_values_are_hidden_without_leaking_the_original() -> None:
    for case in CASES["hide"]:
        hidden = hide_text(case["text"])
        assert case["secret"] not in hidden
        assert f"[hidden: {case['kind']}]" in hidden
        assert task_has_private_data(case["text"])


def test_provider_wrapper_hides_message_text() -> None:
    from airborne.privacy.filter import hide_messages
    from airborne.types import Message

    hidden = hide_messages([Message("user", "password: hunter2")])
    assert "hunter2" not in hidden[0].content
    assert "[hidden: password]" in hidden[0].content


def test_ordinary_task_text_is_unchanged() -> None:
    for text in CASES["keep"]:
        assert hide_text(text) == text
        assert not task_has_private_data(text)

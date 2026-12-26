"""The rules in shield/rules.json, on the cases the Windows client also runs."""

import json
from pathlib import Path

import pytest

from airborne.brain.prompt import system_prompt
from airborne.shield.text import hide, hide_all, spans

CASES = json.loads((Path(__file__).parents[1] / "src/airborne/shield/cases.json").read_text(encoding="utf-8"))


@pytest.mark.parametrize("text, secret, kind", CASES["hide"])
def test_private_values_are_hidden(text, secret, kind):
    out = hide(text)
    assert secret not in out
    assert f"[hidden: {kind}]" in out
    assert hide(out) == out, "hiding twice changes nothing"


@pytest.mark.parametrize("text", CASES["keep"])
def test_ordinary_text_is_left_alone(text):
    assert hide(text) == text, spans(text)


def test_the_words_around_a_value_stay():
    assert hide("pay 4111 1111 1111 1111 to Sam") == "pay [hidden: card] to Sam"


def test_nested_values_are_hidden_too():
    out = hide_all({"a": ["PIN 8841", {"b": ("CVV 582", 3)}]})
    assert "8841" not in repr(out) and "582" not in repr(out)


def test_the_planner_prompt_is_not_changed():
    for platform in ("windows", "macos", "linux"):
        text = system_prompt("pixels", platform=platform)
        assert hide(text) == text


def test_long_text_is_scanned_quickly():
    import time

    text = ("Row 12345 password reset, account 77, code review 2026. " * 4000)[:200_000]
    t = time.perf_counter()
    spans(text)
    assert time.perf_counter() - t < 3

"""Find private values in text and replace them with a fixed placeholder.

The rules are in rules.json, which the Windows client compiles in
(clients/core/src/hide.rs), so both sides read the same list. Checksums keep
ordinary numbers readable: a card number must pass the Luhn check, a SIN its
own, an IBAN mod 97. Names, email addresses, phone numbers, postal addresses,
dates, prices and order numbers are never hidden: tasks need them.

A placeholder names the kind only, never the value, its length or a hash.
"""

from __future__ import annotations

import json
import re
from functools import lru_cache
from pathlib import Path
from typing import Any

RULES: dict[str, Any] = json.loads(Path(__file__).with_name("rules.json").read_text(encoding="utf-8"))
MARK = "[hidden: "

_NEAR_CARD = 200  # an expiry date this close to a card number is the card's
_NEAR_LABEL = 40  # nine digits in a row are a SIN only this close to its label


def _compile(pattern: str) -> re.Pattern[str]:
    # The end of the text is \z in Rust and \Z in Python before 3.14.
    return re.compile(pattern.replace(r"\z", r"\Z"))


_PATTERNS = [(p["kind"], p["group"], p.get("check", ""), _compile(p["re"])) for p in RULES["patterns"]]
_RUN = _compile(RULES["digit_run"])
_EXPIRY = _compile(RULES["expiry"])
_IBAN = _compile(RULES["iban"])
_SIN_LABEL = _compile(RULES["sin_label"])
_ORDINARY_CODE = _compile(RULES["ordinary_code"])
_NOT_SECRET = frozenset(RULES["not_secret"])


def luhn(digits: str) -> bool:
    total = 0
    for i, ch in enumerate(reversed(digits)):
        v = ord(ch) - 48
        if i % 2:
            v = v * 2 - 9 if v > 4 else v * 2
        total += v
    return total % 10 == 0


def card_shape(d: str) -> bool:
    """Length and first digits of the card networks (not the checksum)."""
    n = len(d)
    if d[0] == "4":
        return n in (13, 16, 19)
    if d[:2] in ("34", "37"):
        return n == 15
    if "51" <= d[:2] <= "55" or "2221" <= d[:4] <= "2720":
        return n == 16
    if d[:2] in ("36", "38", "39") or "300" <= d[:3] <= "305":
        return n == 14
    if d[:2] in ("35", "62", "65") or d[:4] == "6011" or "644" <= d[:3] <= "649":
        return 16 <= n <= 19
    return False


def iban_ok(text: str) -> bool:
    s = text.replace(" ", "")
    return 15 <= len(s) <= 34 and int("".join(str(int(c, 36)) for c in s[4:] + s[:4])) % 97 == 1


def _groups(start: int, run: str) -> list[tuple[int, int, str]]:
    """The digit groups of a run such as `4111 1111-1111`, with offsets."""
    return [(start + m.start(), start + m.end(), m.group()) for m in re.finditer("[0-9]+", run)]


def _numbers(text: str) -> list[tuple[int, int, str]]:
    """Cards and SINs: any stretch of whole digit groups with the right shape
    and checksum, so `4111 1111 1111 1111 04 29` still gives the card."""
    out = []
    for m in _RUN.finditer(text):
        if m.start() and text[m.start() - 1].isdigit() or m.end() < len(text) and text[m.end()].isdigit():
            continue
        groups = _groups(m.start(), m.group())
        i = 0
        while i < len(groups):
            digits, hit = "", None
            for j in range(i, len(groups)):
                digits += groups[j][2]
                if len(digits) > 19:
                    break
                if len(digits) >= 13 and card_shape(digits) and luhn(digits):
                    hit = (j, "card")
                elif len(digits) == 9 and luhn(digits):
                    split = [len(g[2]) for g in groups[i : j + 1]] == [3, 3, 3]
                    label = _SIN_LABEL.search(text[max(0, groups[i][0] - _NEAR_LABEL) : groups[i][0]])
                    if label or split and digits[0] not in "08":
                        hit = (j, "sin")
            if hit:
                out.append((groups[i][0], groups[hit[0]][1], hit[1]))
                i = hit[0] + 1
            else:
                i += 1
    return out


def _ibans(text: str) -> list[tuple[int, int, str]]:
    out = []
    for m in _IBAN.finditer(text):
        s = m.group()
        while s and not iban_ok(s):  # the pattern can take the next capitalized word along
            s = s[: s.rfind(" ")] if " " in s else ""
        if s:
            out.append((m.start(), m.start() + len(s), "iban"))
    return out


def _passes(check: str, value: str, before: str) -> bool:
    digits = sum(c.isdigit() for c in value)
    letters = sum(c.isalpha() for c in value)
    if check == "mixed":
        return digits > 0 and letters > 0
    if check == "bank":
        return digits >= 3 and not (digits < 5 and "account" in before.lower())
    if check == "secret":
        return value.strip(".,:!?*•●").lower() not in _NOT_SECRET and value.strip("*•●") != ""
    if check == "strong":
        core = value.strip(".,:!?")
        return letters > 0 and len(core) >= 6 and (digits > 0 or any(not c.isalnum() for c in core))
    if check == "code":
        return 4 <= digits <= 8 and not _ORDINARY_CODE.search(before)
    return True


def spans(text: str) -> list[tuple[int, int, str]]:
    """Private values as (start, end, kind), in order, never overlapping."""
    if not text:
        return []
    found = _numbers(text) + _ibans(text)
    cards = [(a, b) for a, b, kind in found if kind == "card"]
    if cards:
        for m in _EXPIRY.finditer(text):
            if any(a - _NEAR_CARD <= m.start() <= b + _NEAR_CARD for a, b in cards):
                found.append((m.start(), m.end(), "card"))
    for kind, group, check, pattern in _PATTERNS:
        for m in pattern.finditer(text):
            value = m.group(group)
            if MARK in value or value.startswith("[hidden"):
                continue
            # The words up to the value, back to "code" itself: `zip code: 90210`.
            before = text[max(0, m.start() - 24) : m.start(group)]
            if check == "code":
                before = re.sub(r"(?i)\W*(?:is|:)?\W*$", "", before)
            if _passes(check, value, before):
                found.append((m.start(group), m.end(group), kind))
    found.sort(key=lambda s: (s[0], -s[1]))
    out: list[tuple[int, int, str]] = []
    for a, b, kind in found:
        if out and a < out[-1][1]:
            if b > out[-1][1]:
                out[-1] = (out[-1][0], b, out[-1][2])
        else:
            out.append((a, b, kind))
    return out


@lru_cache(maxsize=512)
def hide(text: str) -> str:
    """`text` with every private value replaced by `[hidden: kind]`."""
    out, at = [], 0
    for a, b, kind in spans(text):
        out += [text[at:a], MARK, kind, "]"]
        at = b
    return "".join(out) + text[at:] if out else text


def has_private(text: str) -> bool:
    return bool(spans(text))


def hide_all(value: Any) -> Any:
    """`hide` for every string inside lists, tuples and dicts."""
    if isinstance(value, str):
        return hide(value)
    if isinstance(value, dict):
        return {k: hide_all(v) for k, v in value.items()}
    if isinstance(value, list | tuple):
        return type(value)(hide_all(v) for v in value) if type(value) in (list, tuple) else value
    return value

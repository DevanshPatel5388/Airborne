"""Secret detectors used by text and OCR redaction.

Card numbers are accepted only when they pass the Luhn check. IBANs are
accepted only when they pass the ISO 13616 mod-97 check.
"""

from __future__ import annotations

import math
import re
from collections.abc import Iterable

REDACTED = "[REDACTED]"

CARD_RE = re.compile(r"(?<!\d)(?:\d[ \-]*?){13,19}(?!\d)")
IBAN_RE = re.compile(
    r"\b[A-Z]{2}\d{2}(?:"
    r"[A-Z0-9]{11,30}"
    r"|(?: [A-Z0-9]{4}){2,7}(?: [A-Z0-9]{1,4})?"
    r")\b",
    re.IGNORECASE,
)
SSN_RE = re.compile(r"\b(?!000|666|9\d\d)\d{3}[- ]?(?!00)\d{2}[- ]?(?!0000)\d{4}\b")
SIN_RE = re.compile(r"\b\d{3}[- ]?\d{3}[- ]?\d{3}\b")
JWT_RE = re.compile(r"\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b")
OPENAI_KEY_RE = re.compile(r"\bsk-[A-Za-z0-9_-]{16,}\b")
GITHUB_KEY_RE = re.compile(r"\bgh[pousr]_[A-Za-z0-9]{20,}\b")
AWS_KEY_RE = re.compile(r"\bAKIA[0-9A-Z]{16}\b")
PRIVATE_KEY_RE = re.compile(
    r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
    re.DOTALL,
)
HIGH_ENTROPY_RE = re.compile(r"\b[A-Za-z0-9_\-+/=]{32,}\b")
CVV_RE = re.compile(
    r"\b(?:cvv|cvc|cid|security code)\b[:\s#-]*(\d{3,4})\b",
    re.IGNORECASE,
)
OTP_RE = re.compile(
    r"\b(?:otp|one[- ]time(?: code)?|verification code|auth(?:entication)? code)\b"
    r"(?:\s+code)?[:\s#-]*(\d{6,8})\b",
    re.IGNORECASE,
)
LABELED_SECRET_RE = re.compile(
    r"\b(?:password|passcode|passwd|pin|routing(?: number)?|account number|"
    r"transit(?: number)?|iban|sin|ssn|passport|driver'?s? licen[cs]e)\b"
    r"[:\s#-]*([^\s,;]{3,64})",
    re.IGNORECASE,
)
TRANSIT_RE = re.compile(
    r"\b(?:transit|institution)\b[:\s#-]*(\d{3,5})\b",
    re.IGNORECASE,
)


def luhn_ok(digits: str) -> bool:
    """Return True if ``digits`` is a Luhn-valid number."""

    if not digits.isdigit() or not (13 <= len(digits) <= 19):
        return False
    total = 0
    reverse = digits[::-1]
    for index, char in enumerate(reverse):
        value = int(char)
        if index % 2 == 1:
            value *= 2
            if value > 9:
                value -= 9
        total += value
    return total % 10 == 0


def iban_ok(candidate: str) -> bool:
    """Return True if ``candidate`` is a structurally valid IBAN."""

    compact = re.sub(r"\s+", "", candidate).upper()
    if not re.fullmatch(r"[A-Z]{2}\d{2}[A-Z0-9]{11,30}", compact):
        return False
    rearranged = compact[4:] + compact[:4]
    numeric = "".join(str(int(ch, 36)) for ch in rearranged)
    return int(numeric) % 97 == 1


def sin_ok(candidate: str) -> bool:
    """Return True if ``candidate`` is a Luhn-valid Canadian SIN."""

    digits = re.sub(r"\D", "", candidate)
    if len(digits) != 9:
        return False
    total = 0
    for index, char in enumerate(digits):
        value = int(char)
        if index % 2 == 1:
            value *= 2
            if value > 9:
                value -= 9
        total += value
    return total % 10 == 0


def shannon_entropy(text: str) -> float:
    """Return Shannon entropy in bits per character."""

    if not text:
        return 0.0
    counts: dict[str, int] = {}
    for char in text:
        counts[char] = counts.get(char, 0) + 1
    length = len(text)
    return -sum((count / length) * math.log2(count / length) for count in counts.values())


def high_entropy_secret(token: str) -> bool:
    """Return True if ``token`` looks like a key rather than ordinary text."""

    if len(token) < 32:
        return False
    if token.isdigit() or token.isalpha():
        return False
    classes = sum(
        [
            any(c.islower() for c in token),
            any(c.isupper() for c in token),
            any(c.isdigit() for c in token),
        ]
    )
    return classes >= 2 and shannon_entropy(token) >= 3.5


def find_sensitive_spans(text: str) -> list[tuple[int, int, str]]:
    """Return (start, end, kind) spans that must be redacted.

    Args:
        text: Raw text from OCR, accessibility, clipboard, notes, or tools.

    Returns:
        Non-overlapping spans sorted by start index. Later overlapping matches
        are dropped so replacement stays stable.
    """

    hits: list[tuple[int, int, str]] = []

    for match in PRIVATE_KEY_RE.finditer(text):
        hits.append((match.start(), match.end(), "private_key"))
    for match in JWT_RE.finditer(text):
        hits.append((match.start(), match.end(), "jwt"))
    for match in OPENAI_KEY_RE.finditer(text):
        hits.append((match.start(), match.end(), "api_key"))
    for match in GITHUB_KEY_RE.finditer(text):
        hits.append((match.start(), match.end(), "api_key"))
    for match in AWS_KEY_RE.finditer(text):
        hits.append((match.start(), match.end(), "api_key"))
    for match in CARD_RE.finditer(text):
        digits = re.sub(r"\D", "", match.group(0))
        if luhn_ok(digits):
            hits.append((match.start(), match.end(), "card"))
    for match in IBAN_RE.finditer(text):
        if iban_ok(match.group(0)):
            hits.append((match.start(), match.end(), "iban"))
    for match in SSN_RE.finditer(text):
        hits.append((match.start(), match.end(), "ssn"))
    for match in SIN_RE.finditer(text):
        if sin_ok(match.group(0)):
            hits.append((match.start(), match.end(), "sin"))
    for match in CVV_RE.finditer(text):
        hits.append((match.start(1), match.end(1), "cvv"))
    for match in OTP_RE.finditer(text):
        hits.append((match.start(1), match.end(1), "otp"))
    for match in LABELED_SECRET_RE.finditer(text):
        hits.append((match.start(1), match.end(1), "labeled_secret"))
    for match in TRANSIT_RE.finditer(text):
        hits.append((match.start(1), match.end(1), "transit"))
    for match in HIGH_ENTROPY_RE.finditer(text):
        if high_entropy_secret(match.group(0)):
            hits.append((match.start(), match.end(), "high_entropy"))

    return _dedupe(hits)


def _dedupe(hits: Iterable[tuple[int, int, str]]) -> list[tuple[int, int, str]]:
    ordered = sorted(hits, key=lambda item: (item[0], -(item[1] - item[0])))
    kept: list[tuple[int, int, str]] = []
    last_end = -1
    for start, end, kind in ordered:
        if start < last_end:
            continue
        kept.append((start, end, kind))
        last_end = end
    return kept

"""Detectors for values that must not leave the laptop.

Card numbers need a Luhn check. Canadian SINs need the SIN checksum.
IBANs need the mod-97 check. Labelled secrets need a nearby label.
Ordinary names, emails, phones, addresses, dates, prices and order
numbers are left alone.
"""

from __future__ import annotations

import re

CARD_RE = re.compile(r"(?<!\d)(?:\d[ -]*?){13,19}(?!\d)")
IBAN_RE = re.compile(r"\b[A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]){11,30}\b", re.IGNORECASE)
SIN_RE = re.compile(r"\b\d{3}[- ]?\d{3}[- ]?\d{3}\b")
CVV_RE = re.compile(r"\b(?:cvv|cvc|cid|security code)\b[:\s#-]*(\d{3,4})\b", re.IGNORECASE)
EXPIRY_RE = re.compile(r"\b(?:exp(?:iry|iration)?|valid thru)\b[:\s#-]*(\d{2}\s*/\s*\d{2,4})\b", re.IGNORECASE)
OTP_RE = re.compile(
    r"\b(?:otp|one[- ]time(?: code)?|verification code|auth(?:entication)? code|2fa)\b"
    r"(?:\s+code)?[:\s#-]*(\d{4,8})\b",
    re.IGNORECASE,
)
PASSWORD_RE = re.compile(
    r"\b(?:password|passcode|passwd|passphrase|pin)\b[:\s#-]*([^\s,;]{3,64})",
    re.IGNORECASE,
)
BANK_RE = re.compile(
    r"\b(?:transit(?: number)?|institution(?: number)?|account(?: number)?|routing(?: number)?)\b"
    r"[:\s#-]*(\d[\d -]{2,20}\d)",
    re.IGNORECASE,
)
KEY_RE = re.compile(
    r"\b(?:sk-[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|"
    r"eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})\b"
)
PRIVATE_KEY_RE = re.compile(
    r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
    re.DOTALL,
)
RECOVERY_RE = re.compile(
    r"\b(?:recovery phrase|seed phrase|mnemonic)\b[:\s#-]*((?:[a-z]+(?:\s+|$)){12,24})",
    re.IGNORECASE,
)


def luhn_ok(digits: str) -> bool:
    """Return True when ``digits`` passes the Luhn check."""

    if not digits.isdigit() or not 13 <= len(digits) <= 19:
        return False
    total = 0
    for index, char in enumerate(reversed(digits)):
        value = int(char)
        if index % 2 == 1:
            value *= 2
            if value > 9:
                value -= 9
        total += value
    return total % 10 == 0


def sin_ok(digits: str) -> bool:
    """Return True when nine digits pass the Canadian SIN checksum."""

    if len(digits) != 9 or not digits.isdigit() or digits[0] == "0":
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


def iban_ok(text: str) -> bool:
    """Return True when ``text`` passes the IBAN mod-97 check."""

    compact = re.sub(r"\s+", "", text).upper()
    if not re.fullmatch(r"[A-Z]{2}\d{2}[A-Z0-9]{11,30}", compact):
        return False
    rearranged = compact[4:] + compact[:4]
    numeric = "".join(str(ord(char) - 55) if char.isalpha() else char for char in rearranged)
    return int(numeric) % 97 == 1


def find_spans(text: str) -> list[tuple[int, int, str]]:
    """Return non-overlapping (start, end, kind) spans, earliest first."""

    spans: list[tuple[int, int, str]] = []

    def add(start: int, end: int, kind: str) -> None:
        if start < end:
            spans.append((start, end, kind))

    for match in CARD_RE.finditer(text):
        digits = re.sub(r"\D", "", match.group())
        if luhn_ok(digits):
            add(match.start(), match.end(), "card")
    for match in IBAN_RE.finditer(text):
        if iban_ok(match.group()):
            add(match.start(), match.end(), "iban")
    for match in SIN_RE.finditer(text):
        digits = re.sub(r"\D", "", match.group())
        if sin_ok(digits):
            add(match.start(), match.end(), "sin")
    for regex, kind in (
        (CVV_RE, "card"),
        (EXPIRY_RE, "card"),
        (OTP_RE, "code"),
        (PASSWORD_RE, "password"),
        (BANK_RE, "bank"),
        (RECOVERY_RE, "key"),
    ):
        for match in regex.finditer(text):
            add(match.start(1), match.end(1), kind)
    for match in KEY_RE.finditer(text):
        add(match.start(), match.end(), "key")
    for match in PRIVATE_KEY_RE.finditer(text):
        add(match.start(), match.end(), "key")

    spans.sort(key=lambda item: (item[0], -(item[1] - item[0])))
    chosen: list[tuple[int, int, str]] = []
    cursor = 0
    for start, end, kind in spans:
        if start < cursor:
            continue
        chosen.append((start, end, kind))
        cursor = end
    return chosen

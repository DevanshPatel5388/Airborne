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
VOID_CHEQUE_RE = re.compile(r"\b\d{5}-\d{3}-\d{7,12}\b")
EMAIL_RE = re.compile(r"\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}\b", re.IGNORECASE)
PHONE_RE = re.compile(
    r"(?<!\d)(?:\+\d{1,3}[\s.-]*)?(?:\(?\d{3}\)?[\s.-]*)\d{3}[\s.-]*\d{4}(?!\d)"
    r"|(?<!\d)\+\d{1,3}[\s.-]*\d(?:[\d\s().-]{6,}\d)(?!\d)"
)
POSTAL_RE = re.compile(
    r"\b[ABCEGHJ-NPRSTVXY]\d[ABCEGHJ-NPRSTV-Z][ -]?\d[ABCEGHJ-NPRSTV-Z]\d\b",
    re.IGNORECASE,
)
CODE_VALUE_RE = re.compile(r"(?<!\d)(?:\d[\s-]?){3,7}\d(?!\d)")
CODE_LABEL_RE = re.compile(
    r"\b(?:verification(?:\s+code)?|security\s+code|one[- ]time(?:\s+code)?|"
    r"otp|2fa|code)\b",
    re.IGNORECASE,
)
DOB_LABEL_RE = re.compile(r"\b(?:dob|date\s+of\s+birth|birth(?:\s+date)?)\b", re.IGNORECASE)
DOB_VALUE_RE = re.compile(
    r"\b(?:\d{4}-\d{2}-\d{2}|"
    r"(?:jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|jun(?:e)?|"
    r"jul(?:y)?|aug(?:ust)?|sep(?:t(?:ember)?)?|oct(?:ober)?|nov(?:ember)?|"
    r"dec(?:ember)?)\s+\d{1,2},?\s+\d{4})\b",
    re.IGNORECASE,
)
TOKEN_RE = re.compile(r"\S+")
SECRET_LABELS = frozenset(
    {
        "password",
        "passcode",
        "passwd",
        "pwd",
        "pw",
        "pass",
        "pin",
        "secret",
        "token",
        "api",
        "security",
    }
)
BANK_LABELS = frozenset(
    {
        "transit",
        "institution",
        "branch",
        "account",
        "acct",
        "chequing",
        "savings",
    }
)
SEPARATORS = frozenset({":", "=", "-", "→", "->", "is", "was"})
VALUE_STOPWORDS = frozenset(
    {
        "is",
        "was",
        "the",
        "a",
        "an",
        "my",
        "your",
        "for",
        "of",
        "to",
        "and",
        "or",
        "key",
        "answer",
        "number",
        "code",
    }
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


def find_sensitive_spans(
    text: str,
    *,
    redact_contact_info: bool | None = None,
) -> list[tuple[int, int, str]]:
    """Return (start, end, kind) spans that must be redacted.

    Args:
        text: Raw text from OCR, accessibility, clipboard, notes, or tools.
        redact_contact_info: When None, read the config toggle. Default is on.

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
    hits.extend(_nearby_code_spans(text))
    hits.extend(_dob_spans(text))
    for match in LABELED_SECRET_RE.finditer(text):
        hits.append((match.start(1), match.end(1), "labeled_secret"))
    for match in TRANSIT_RE.finditer(text):
        hits.append((match.start(1), match.end(1), "transit"))
    hits.extend(_labeled_secret_spans(text))
    hits.extend(_canadian_banking_spans(text))
    for match in VOID_CHEQUE_RE.finditer(text):
        hits.append((match.start(), match.end(), "void_cheque"))
    if _contact_info_enabled(redact_contact_info):
        for match in EMAIL_RE.finditer(text):
            hits.append((match.start(), match.end(), "email"))
        for match in PHONE_RE.finditer(text):
            hits.append((match.start(), match.end(), "phone"))
        for match in POSTAL_RE.finditer(text):
            hits.append((match.start(), match.end(), "postal"))
    for match in HIGH_ENTROPY_RE.finditer(text):
        if high_entropy_secret(match.group(0)):
            hits.append((match.start(), match.end(), "high_entropy"))

    return _dedupe(hits)


def _nearby_code_spans(text: str) -> list[tuple[int, int, str]]:
    """Redact 4 to 8 digit codes that sit near a verification label."""

    hits: list[tuple[int, int, str]] = []
    labels = list(CODE_LABEL_RE.finditer(text))
    if not labels:
        return hits
    for match in CODE_VALUE_RE.finditer(text):
        digits = re.sub(r"\D", "", match.group(0))
        if not 4 <= len(digits) <= 8:
            continue
        near = any(
            abs(match.start() - label.end()) <= 24 or abs(label.start() - match.end()) <= 24
            for label in labels
        )
        if near:
            hits.append((match.start(), match.end(), "otp"))
    return hits


def _dob_spans(text: str) -> list[tuple[int, int, str]]:
    """Redact a date only when a birth label is nearby."""

    hits: list[tuple[int, int, str]] = []
    labels = list(DOB_LABEL_RE.finditer(text))
    if not labels:
        return hits
    for match in DOB_VALUE_RE.finditer(text):
        near = any(
            0 <= match.start() - label.end() <= 24 or 0 <= label.start() - match.end() <= 16
            for label in labels
        )
        if near:
            hits.append((match.start(), match.end(), "dob"))
    return hits


def _contact_info_enabled(override: bool | None) -> bool:
    if override is not None:
        return override
    try:
        from brain.runtime import load_runtime_config

        return load_runtime_config().redact_contact_info
    except Exception:
        return True


def _tokens(text: str) -> list[tuple[int, int, str]]:
    tokens: list[tuple[int, int, str]] = []
    for match in TOKEN_RE.finditer(text):
        raw = match.group(0)
        start = match.start()
        parts = re.split(r"([:=\-→])", raw)
        cursor = start
        for part in parts:
            if not part:
                continue
            tokens.append((cursor, cursor + len(part), part))
            cursor += len(part)
    return tokens


def _bare(token: str) -> str:
    return token.strip(".,;:!?()[]{}\"'").lower()


def _labeled_secret_spans(text: str) -> list[tuple[int, int, str]]:
    """Redact a secret value that follows a label within about four words."""

    tokens = _tokens(text)
    hits: list[tuple[int, int, str]] = []
    index = 0
    while index < len(tokens):
        label_width = _secret_label_width(tokens, index)
        if label_width == 0:
            index += 1
            continue
        value = _value_after(tokens, index + label_width, window=4)
        if value is not None:
            start, end, raw = value
            cleaned = raw.strip(".,;:!?")
            lead = raw.find(cleaned)
            begin = start + max(lead, 0)
            hits.append((begin, begin + len(cleaned), "labeled_secret"))
        index += label_width
    return hits


def _secret_label_width(tokens: list[tuple[int, int, str]], index: int) -> int:
    word = _bare(tokens[index][2])
    nxt = _bare(tokens[index + 1][2]) if index + 1 < len(tokens) else ""
    if word == "api" and nxt == "key":
        return 2
    if word == "security" and nxt == "answer":
        return 2
    if word in SECRET_LABELS and word not in {"api", "security"}:
        return 1
    return 0


def _value_after(
    tokens: list[tuple[int, int, str]],
    start: int,
    *,
    window: int,
) -> tuple[int, int, str] | None:
    seen = 0
    index = start
    while index < len(tokens) and seen < window:
        raw = tokens[index][2]
        bare = _bare(raw)
        if bare in SEPARATORS or raw in SEPARATORS or bare == "":
            index += 1
            continue
        seen += 1
        if bare in VALUE_STOPWORDS:
            index += 1
            continue
        if _looks_like_secret_value(bare):
            return tokens[index]
        return None
    return None


def _looks_like_secret_value(value: str) -> bool:
    if len(value) < 3:
        return False
    if value in SECRET_LABELS or value in BANK_LABELS:
        return False
    has_digit = any(ch.isdigit() for ch in value)
    has_symbol = any(not ch.isalnum() for ch in value)
    return has_digit or has_symbol or len(value) >= 8


def _canadian_banking_spans(text: str) -> list[tuple[int, int, str]]:
    """Redact transit, institution, and account numbers near banking labels."""

    tokens = _tokens(text)
    label_indexes = [
        index for index, (_start, _end, raw) in enumerate(tokens) if _bare(raw) in BANK_LABELS
    ]
    if not label_indexes:
        return []
    hits: list[tuple[int, int, str]] = []
    for index, (start, end, raw) in enumerate(tokens):
        digits = re.sub(r"\D", "", raw)
        if not digits or digits != raw.strip(".,;:"):
            # Keep pure digit tokens, including those with trailing punctuation.
            if not re.fullmatch(r"\d{3,12}[.,;:]?", raw):
                continue
            digits = re.sub(r"\D", "", raw)
        if not any(abs(index - label) <= 5 for label in label_indexes):
            continue
        if len(digits) == 5:
            hits.append((start, start + 5, "transit"))
        elif len(digits) == 3:
            hits.append((start, start + 3, "institution"))
        elif 7 <= len(digits) <= 12:
            hits.append((start, start + len(digits), "account"))
        elif end > start and raw[: len(digits)] == digits:
            continue
    return hits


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

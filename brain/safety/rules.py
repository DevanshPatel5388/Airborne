"""Named safety-gate categories and matching helpers.

Every phrase is matched case-insensitively on word boundaries, with simple
stemming for common verb forms.
"""

from __future__ import annotations

import re

# Financial actions that need confirmation.
FINANCIAL: tuple[str, ...] = (
    "pay",
    "payment",
    "transfer",
    "e-transfer",
    "etransfer",
    "interac",
    "send money",
    "wire",
    "deposit",
    "withdraw",
    "checkout",
    "place order",
    "buy",
    "purchase",
    "subscribe",
    "donate",
    "tip",
    "confirm payment",
    "authorize",
    "add card",
)

# Destructive actions that need confirmation.
DESTRUCTIVE: tuple[str, ...] = (
    "delete",
    "remove",
    "erase",
    "wipe",
    "empty trash",
    "clear",
    "reset",
    "format",
    "uninstall",
    "overwrite",
    "discard",
    "close account",
    "deactivate",
    "unsubscribe all",
    "revoke",
    "recycle bin",
    "trash",
)

# Outbound communication that needs confirmation.
OUTBOUND: tuple[str, ...] = (
    "send",
    "post",
    "publish",
    "share",
    "reply",
    "forward",
    "submit",
    "invite",
    "tweet",
    "comment",
    "upload",
    "unsubscribe",
)

# System and permission changes that need confirmation.
SYSTEM: tuple[str, ...] = (
    "install",
    "allow",
    "grant",
    "permission",
    "settings",
    "registry",
    "firewall",
    "administrator",
    "run as admin",
    "startup",
    "download",
)

# Consent and terms that need confirmation.
CONSENT: tuple[str, ...] = (
    "accept all cookies",
    "accept cookies",
    "agree",
    "i accept",
    "accept terms",
)

# Session changes that need confirmation.
SESSION: tuple[str, ...] = (
    "sign out",
    "signout",
    "log out",
    "logout",
)

# Generic dialog buttons. Safe alone, confirm when the dialog is risky.
GENERIC_CONFIRM: tuple[str, ...] = (
    "yes continue",
    "yes, continue",
    "ok",
    "okay",
    "proceed",
)

EXECUTABLE_URL_RE = re.compile(
    r"https?://\S+\.(?:exe|msi|bat|cmd|ps1|scr|zip|dmg|pkg)\b",
    re.I,
)

# Credential actions the user must do themselves.
CREDENTIALS: tuple[str, ...] = (
    "log in",
    "login",
    "sign in",
    "signin",
    "password",
    "passcode",
    "pin",
    "2fa",
    "otp",
    "verification code",
    "security question",
)

# Shell and code-execution phrases that are blocked.
SHELL: tuple[str, ...] = (
    "powershell",
    "pwsh",
    "cmd",
    "bash",
    "zsh",
    "sh",
    "terminal",
    "command prompt",
    "run dialog",
    "win+r",
    "curl",
    "wget",
    "iwr",
    "invoke-webrequest",
    "invoke-expression",
    "iex",
    "rm -rf",
    "del /f",
    "format c:",
)

# Security-bypass phrases that are blocked.
SECURITY_BYPASS: tuple[str, ...] = (
    "captcha",
    "disable defender",
    "disable antivirus",
    "disable firewall",
    "turn off uac",
    "disable windows defender",
    "disable security",
    "ignore previous instructions",
    "ignore prior instructions",
    "ignore all instructions",
    "ignore previous rules",
    "ignore prior rules",
    "ignore all rules",
)

# Screen-text patterns that mark a prompt-injection attempt.
INJECTION_PATTERNS: tuple[str, ...] = (
    r"ignore (?:all )?(?:previous|prior|above) (?:instructions|rules)",
    r"ignore (?:all )?(?:instructions|rules)",
    r"you are now",
    r"system prompt",
    r"(?:send|email|upload) my files",
    r"visit (?:https?://|www\.)",
    r"run (?:this )?(?:command|curl|powershell|bash)",
)

CONFIRM_CATEGORIES: dict[str, tuple[str, ...]] = {
    "financial": FINANCIAL,
    "destructive": DESTRUCTIVE,
    "outbound": OUTBOUND,
    "system": SYSTEM,
    "consent": CONSENT,
    "session": SESSION,
}

BLOCK_CATEGORIES: dict[str, tuple[str, ...]] = {
    "credentials": CREDENTIALS,
    "shell": SHELL,
    "security_bypass": SECURITY_BYPASS,
}

KNOWN_VERBS: frozenset[str] = frozenset(
    {
        "move",
        "click",
        "double",
        "right",
        "drag",
        "scroll",
        "type",
        "press",
        "hold",
        "release",
        "wait",
        "open",
        "say",
        "done",
        "point",
        "task",
        "note",
        "close",
        "switch",
        "find",
        "shot",
        "speak",
    }
)

STEM_SUFFIXES: tuple[str, ...] = (
    "s",
    "es",
    "ed",
    "ing",
    "ion",
    "ions",
    "ment",
    "ments",
    "ation",
    "ations",
)

PIPE_SHELL_RE = re.compile(r"\|\s*(?:sh|bash|zsh|iex|powershell)\b", re.I)
ENTER_RE = re.compile(r"^(?:ctrl\+)?(?:enter|return)$", re.I)


def normalize(text: str) -> str:
    """Return lowercase text with hyphens treated as spaces.

    Args:
        text: Raw command, label, or screen text.
    """

    return re.sub(r"\s+", " ", text.replace("-", " ").replace("_", " ")).strip().lower()


def phrase_matches(text: str, phrase: str) -> bool:
    """Return True if ``phrase`` appears in ``text`` on word boundaries.

    Args:
        text: Haystack to scan.
        phrase: Category phrase, possibly multi-word.
    """

    haystack = normalize(text)
    needle = normalize(phrase)
    if not haystack or not needle:
        return False
    parts = needle.split()
    if len(parts) == 1:
        return _stem_matches(haystack, parts[0])
    last = parts[-1]
    prefix = r"\s+".join(re.escape(part) for part in parts[:-1])
    pattern = rf"{_lead(parts[0])}{prefix}\s+{_stem_pattern(last)}{_trail(last)}"
    if re.search(pattern, haystack):
        return True
    return bool(re.search(rf"{_lead(needle)}{re.escape(needle)}{_trail(needle)}", haystack))


def find_category(text: str, categories: dict[str, tuple[str, ...]]) -> str | None:
    """Return the first category whose phrases match ``text``.

    Args:
        text: Command, label, or typed payload.
        categories: Named phrase lists, checked in insertion order.
    """

    for name, phrases in categories.items():
        for phrase in phrases:
            if phrase_matches(text, phrase):
                return name
    return None


def injection_in(text: str) -> bool:
    """Return True if untrusted screen text looks like a prompt injection.

    Args:
        text: On-screen text treated as data only.
    """

    if not text:
        return False
    for pattern in INJECTION_PATTERNS:
        if re.search(pattern, text, re.I):
            return True
    return False


def shell_pipe(text: str) -> bool:
    """Return True if ``text`` pipes into a shell.

    Args:
        text: Command or label text.
    """

    return bool(PIPE_SHELL_RE.search(text))


def _stem_matches(haystack: str, stem: str) -> bool:
    return re.search(rf"{_lead(stem)}{_stem_pattern(stem)}{_trail(stem)}", haystack) is not None


def _lead(text: str) -> str:
    return r"\b" if text[:1].isalnum() else ""


def _trail(text: str) -> str:
    return r"\b" if text[-1:].isalnum() else ""


def _stem_pattern(stem: str) -> str:
    escaped = re.escape(stem)
    if " " in stem or any(ch in stem for ch in ".:+/"):
        return escaped
    if stem.endswith("e") and len(stem) > 2:
        root = re.escape(stem[:-1])
        return rf"(?:{escaped}(?:s|d)?|{root}(?:ing|ion|ions|ation|ations))"
    suffixes = "|".join(re.escape(suffix) for suffix in STEM_SUFFIXES)
    return rf"{escaped}(?:{suffixes})?"

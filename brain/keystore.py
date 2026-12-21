"""API key storage. Keys go to the OS keychain, never to config files or logs."""

from __future__ import annotations

import os
from typing import Protocol

SERVICE = "Airborne"
ACCOUNT = "provider-api-key"


class KeyStore(Protocol):
    """Minimal secret store."""

    def get(self) -> str | None:
        """Return the stored API key, or None."""

    def set(self, key: str) -> None:
        """Store the API key."""

    def delete(self) -> None:
        """Remove the API key."""

    def get_named(self, account: str) -> str | None:
        """Return one named secret, or None."""

    def set_named(self, account: str, key: str) -> None:
        """Store one named secret."""


class MemoryKeyStore:
    """In-memory store for tests. Never writes to disk."""

    def __init__(self) -> None:
        self._key: str | None = None
        self._named: dict[str, str] = {}

    def get(self) -> str | None:
        return self._key

    def set(self, key: str) -> None:
        self._key = key

    def delete(self) -> None:
        self._key = None

    def get_named(self, account: str) -> str | None:
        return self._named.get(account)

    def set_named(self, account: str, key: str) -> None:
        self._named[account] = key


class KeyringStore:
    """Windows Credential Manager / macOS Keychain via keyring."""

    def get(self) -> str | None:
        import keyring

        try:
            return keyring.get_password(SERVICE, ACCOUNT)
        except Exception:
            return None

    def set(self, key: str) -> None:
        import keyring

        keyring.set_password(SERVICE, ACCOUNT, key)

    def delete(self) -> None:
        import keyring

        try:
            keyring.delete_password(SERVICE, ACCOUNT)
        except Exception:
            return

    def get_named(self, account: str) -> str | None:
        import keyring

        try:
            return keyring.get_password(SERVICE, account)
        except Exception:
            return None

    def set_named(self, account: str, key: str) -> None:
        import keyring

        keyring.set_password(SERVICE, account, key)


def default_keystore() -> KeyStore:
    """Return the process keystore. Tests set AIRBORNE_KEYSTORE=memory."""

    if os.environ.get("AIRBORNE_KEYSTORE") == "memory":
        return _MEMORY
    return KeyringStore()


_MEMORY = MemoryKeyStore()


def scrub(text: str, key: str | None) -> str:
    """Remove an API key from text before logging or display."""

    if not key:
        return text
    return text.replace(key, "[REDACTED]")

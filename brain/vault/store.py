"""Optional local secret vault. Off unless the user enables it.

Secrets are encrypted with AES-256-GCM. The model never receives the value.
Banking, payment, and card secrets are refused.
"""

from __future__ import annotations

import json
import os
from dataclasses import dataclass
from pathlib import Path

from brain.paths import data_dir
from brain.privacy.patterns import find_sensitive_spans

BLOCKED_KINDS = {"card", "iban", "cvv"}


@dataclass
class SecretRecord:
    name: str
    app: str
    domain: str
    nonce: bytes
    ciphertext: bytes


class Vault:
    """Encrypted local vault bound to an app or exact domain."""

    def __init__(self, key: bytes, path: Path | None = None, enabled: bool = False) -> None:
        if len(key) != 32:
            raise ValueError("vault key must be 32 bytes")
        self.key = key
        self.path = path or (data_dir() / "vault.json")
        self.enabled = enabled

    def put(self, name: str, value: str, *, app: str, domain: str) -> None:
        if not self.enabled:
            raise RuntimeError("vault is off")
        kinds = {kind for _s, _e, kind in find_sensitive_spans(value)}
        if kinds & BLOCKED_KINDS or "bank" in domain or "pay" in domain:
            raise ValueError("banking, payments, and card numbers are never stored")
        nonce = os.urandom(12)
        ciphertext = _aesgcm_encrypt(self.key, nonce, value.encode("utf-8"), name.encode())
        records = self._load()
        records[name] = {
            "app": app,
            "domain": domain,
            "nonce": nonce.hex(),
            "ciphertext": ciphertext.hex(),
        }
        self.path.write_text(json.dumps(records), encoding="utf-8")

    def type_secret(
        self,
        name: str,
        *,
        app: str,
        domain: str,
        approved: bool,
    ) -> str:
        """Return the secret only after approval and a domain/app match."""

        if not self.enabled:
            raise RuntimeError("vault is off")
        if not approved:
            raise PermissionError("vault use needs approval")
        record = self._load().get(name)
        if record is None:
            raise KeyError(name)
        if record["domain"] != domain or record["app"] != app:
            raise PermissionError("secret is bound to a different app or domain")
        value = _aesgcm_decrypt(
            self.key,
            bytes.fromhex(record["nonce"]),
            bytes.fromhex(record["ciphertext"]),
            name.encode(),
        ).decode("utf-8")
        return value

    def _load(self) -> dict[str, dict[str, str]]:
        if not self.path.exists():
            return {}
        data = json.loads(self.path.read_text(encoding="utf-8"))
        return data if isinstance(data, dict) else {}


def _aesgcm_encrypt(key: bytes, nonce: bytes, plaintext: bytes, aad: bytes) -> bytes:
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM

    return AESGCM(key).encrypt(nonce, plaintext, aad)


def _aesgcm_decrypt(key: bytes, nonce: bytes, ciphertext: bytes, aad: bytes) -> bytes:
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM

    return AESGCM(key).decrypt(nonce, ciphertext, aad)

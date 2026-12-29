"""Sign a release so the built-in updater accepts it.

The updater (src/airborne/update.py) installs a release only when its
`airborne-update.json` is signed with an Ed25519 key whose public half ships
in the build (src/airborne/update_keys.json). The private key must never be
on GitHub: with it there, a hijacked account or workflow could ship an
update. So this runs on the maintainer's own computer, on the files of a
draft release, and is not part of any workflow.

Once, to make the key:

    python scripts/sign_update.py keygen --private ~/airborne-update.key

    Keep the file offline and backed up. Put the printed entry into the
    "keys" list of src/airborne/update_keys.json and ship a release with
    it: builds before that one hold no key and never update themselves.

For each release, after the Release workflow made the draft:

    gh release download vX.Y.Z --dir rel --pattern "Airborne-*"
    python scripts/sign_update.py sign --key ~/airborne-update.key --version X.Y.Z --dir rel
    gh release upload vX.Y.Z rel/airborne-update.json rel/airborne-update.json.sig

    Then publish the draft. `--team-id` names the Developer ID team of a
    notarized DMG, `--publisher` the signer of a signed MSI; leave them out
    for unsigned builds.

Needs `cryptography` (already a pinned dependency of the brain).
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAMES = {
    "macos-arm64": "Airborne-macOS.dmg",
    "windows-x64": "Airborne-windows-x64.msi",
    "linux-x86_64": "Airborne-linux-x86_64.AppImage",
}


def keygen(private: Path) -> dict:
    """Write a new private key (base64 of the raw 32 bytes, owner-only) and
    return the entry for update_keys.json. Never overwrites a key."""
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    key = Ed25519PrivateKey.generate()
    raw = serialization.Encoding.Raw
    secret = key.private_bytes(raw, serialization.PrivateFormat.Raw, serialization.NoEncryption())
    fd = os.open(private, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "wb") as f:
        f.write(base64.b64encode(secret) + b"\n")
    public = key.public_key().public_bytes(raw, serialization.PublicFormat.Raw)
    return {"id": datetime.now(timezone.utc).strftime("%Y-%m"), "ed25519": base64.b64encode(public).decode()}


def manifest(version: str, folder: Path, repo: str, published: str, team_id=None, publisher=None) -> dict:
    assets = {}
    for platform, name in NAMES.items():
        path = folder / name
        if not path.is_file():
            continue
        digest = hashlib.sha256()
        with path.open("rb") as f:
            for block in iter(lambda: f.read(1 << 20), b""):
                digest.update(block)
        asset = {"name": name, "sha256": digest.hexdigest(), "size": path.stat().st_size}
        if platform == "macos-arm64":
            asset["team_id"] = team_id
        if platform == "windows-x64":
            asset["publisher"] = publisher
        assets[platform] = asset
    if not assets:
        raise SystemExit(f"no installer in {folder}: expected one of {', '.join(NAMES.values())}")
    return {
        "schema": 1,
        "version": version,
        "tag": f"v{version}",
        "published": published,
        "notes_url": f"https://github.com/{repo}/releases/tag/v{version}",
        "assets": assets,
    }


def sign(key_file: Path, version: str, folder: Path, team_id=None, publisher=None, published=None) -> list[Path]:
    """Write the manifest and its signature into `folder`, after checking
    that the updater itself reads and verifies them."""
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    sys.path.insert(0, str(ROOT / "src"))
    from airborne import update

    key = Ed25519PrivateKey.from_private_bytes(base64.b64decode(key_file.read_bytes().strip(), validate=True))
    published = published or datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    data = manifest(version, folder, update.FEED_REPO, published, team_id, publisher)
    raw = (json.dumps(data, indent=2) + "\n").encode()
    signature = base64.b64encode(key.sign(raw)) + b"\n"
    raw_format = serialization.Encoding.Raw
    public = key.public_key().public_bytes(raw_format, serialization.PublicFormat.Raw)
    update.verify_signature(raw, signature, [public])
    update.parse_manifest(raw)
    if public not in update.load_keys(update.KEYS_FILE):
        print(
            "warning: this key's public half is not in src/airborne/update_keys.json,"
            " so builds from this tree will refuse the update",
            file=sys.stderr,
        )
    out = [folder / update.MANIFEST_NAME, folder / update.SIGNATURE_NAME]
    out[0].write_bytes(raw)
    out[1].write_bytes(signature)
    return out


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(prog="sign_update", description=__doc__.splitlines()[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    k = sub.add_parser("keygen", help="make the update key (once)")
    k.add_argument("--private", required=True, type=Path, help="where to write the private key; must not exist")
    s = sub.add_parser("sign", help="write airborne-update.json and its signature for a release's files")
    s.add_argument("--key", required=True, type=Path, help="the private key file from keygen")
    s.add_argument("--version", required=True, help="X.Y.Z, without the v")
    s.add_argument("--dir", required=True, type=Path, help="folder holding the release's installers")
    s.add_argument("--team-id", help="Developer ID team of a notarized DMG")
    s.add_argument("--publisher", help="signer name of a signed MSI")
    s.add_argument("--published", help="ISO time; default now (UTC)")
    a = p.parse_args(argv)
    if a.cmd == "keygen":
        entry = keygen(a.private)
        print(f"private key written to {a.private}: keep it offline, never in the repository or on GitHub")
        print("add this entry to the keys list of src/airborne/update_keys.json:")
        print(json.dumps(entry, indent=2))
        return 0
    for path in sign(a.key, a.version, a.dir, a.team_id, a.publisher, a.published):
        print(path)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

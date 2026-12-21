"""Static checks: network calls stay in egress, and source has no stray URLs."""

from __future__ import annotations

import ast
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EGRESS = ROOT / "brain" / "net" / "egress.py"
LOCAL_NET = ROOT / "brain" / "net" / "local.py"
SHELL_LINK = ROOT / "shell-windows" / "airborne_shell" / "link.py"
PROVIDER_HOSTS = ROOT / "brain" / "net" / "provider_hosts.py"

NETWORK_MODULES = frozenset(
    {
        "httpx",
        "requests",
        "aiohttp",
        "urllib.request",
        "urllib3",
        "http.client",
        "socket",
    }
)

URL_RE = re.compile(r"https?://[^\s\"'<>]+", re.IGNORECASE)
LOOPBACK_HOSTS = ("127.0.0.1", "localhost", "[::1]", "::1")
CODE_SUFFIXES = {".py", ".toml", ".ps1", ".json", ".swift"}
SKIP_DIRS = {
    ".git",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".ruff_cache",
    "airborne.egg-info",
}


def _iter_files(
    suffixes: set[str] | None = None, *, skip_tests: bool = False
) -> list[Path]:
    files: list[Path] = []
    for path in ROOT.rglob("*"):
        if not path.is_file():
            continue
        if any(part in SKIP_DIRS or part.endswith(".egg-info") for part in path.parts):
            continue
        if skip_tests and "tests" in path.parts:
            continue
        if suffixes is not None and path.suffix.lower() not in suffixes:
            continue
        files.append(path)
    return files


def _imported_modules(tree: ast.AST) -> set[str]:
    names: set[str] = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for alias in node.names:
                names.add(alias.name)
        elif isinstance(node, ast.ImportFrom) and node.module:
            names.add(node.module)
    return names


def test_only_egress_imports_http_clients() -> None:
    offenders: list[str] = []
    scan_roots = [ROOT / "brain", ROOT / "shell-windows"]
    paths: list[Path] = []
    for root in scan_roots:
        paths.extend(root.rglob("*.py"))
    for path in paths:
        if path in {EGRESS, LOCAL_NET, SHELL_LINK}:
            continue
        tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
        imported = _imported_modules(tree)
        bad = sorted(
            name
            for name in imported
            if name in NETWORK_MODULES or name.split(".")[0] in NETWORK_MODULES
        )
        if bad:
            offenders.append(f"{path.relative_to(ROOT)}: {bad}")
    assert offenders == [], "network imports outside egress.py:\n" + "\n".join(offenders)


def test_hardcoded_external_urls_are_confined() -> None:
    from brain.net.provider_hosts import PROVIDER_HOSTS as HOSTS
    from brain.net.provider_hosts import SIGNUP_HOSTS

    allowed_hosts = set(HOSTS.values()) | set(SIGNUP_HOSTS)
    offenders: list[str] = []
    for path in _iter_files(CODE_SUFFIXES, skip_tests=True):
        if path == PROVIDER_HOSTS:
            continue
        text = path.read_text(encoding="utf-8")
        for match in URL_RE.findall(text):
            host = match.split("/")[2].split("@")[-1].split(":")[0].lower()
            if host in LOOPBACK_HOSTS or host in allowed_hosts:
                continue
            offenders.append(f"{path.relative_to(ROOT)}: {match}")
    assert offenders == [], "hard-coded external URLs:\n" + "\n".join(offenders)


def test_provider_host_file_lists_only_known_api_hosts() -> None:
    from brain.net.provider_hosts import PROVIDER_HOSTS as HOSTS

    text = PROVIDER_HOSTS.read_text(encoding="utf-8")
    for match in URL_RE.findall(text):
        raise AssertionError(f"provider_hosts.py should list hostnames, not URLs: {match}")
    for host in HOSTS.values():
        assert host in text


def _from_codes(codes: tuple[int, ...]) -> str:
    return "".join(chr(code) for code in codes)


def test_credit_names_appear_only_in_notice_and_readme() -> None:
    first = _from_codes((102, 114, 101, 101, 102, 97, 108, 108))
    second = _from_codes((119, 97, 108, 105, 100))
    allowed = {ROOT / "README.md", ROOT / "NOTICE"}
    offenders: list[str] = []
    for path in _iter_files():
        if path in allowed:
            continue
        try:
            text = path.read_text(encoding="utf-8").lower()
        except UnicodeDecodeError:
            continue
        if first in text or second in text:
            offenders.append(str(path.relative_to(ROOT)))
    assert offenders == [], "credit names found outside README/NOTICE: " + ", ".join(offenders)


def test_no_original_project_endpoints() -> None:
    blocked_bits = (
        "github.io/" + _from_codes((102, 114, 101, 101, 102, 97, 108, 108)),
        _from_codes((102, 114, 101, 101, 102, 97, 108, 108)) + ".run",
        _from_codes((119, 97, 108, 105, 100)) + "boulanouar",
    )
    offenders: list[str] = []
    for path in _iter_files():
        try:
            text = path.read_text(encoding="utf-8").lower()
        except UnicodeDecodeError:
            continue
        for bit in blocked_bits:
            if bit in text:
                offenders.append(f"{path.relative_to(ROOT)}: {bit}")
    assert offenders == [], "blocked endpoints:\n" + "\n".join(offenders)

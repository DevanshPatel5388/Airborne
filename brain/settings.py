"""Persist privacy settings that the shell settings screen can change."""

from __future__ import annotations

from pathlib import Path

from brain.config import DEFAULT_CONFIG_PATH
from brain.paths import data_dir
from brain.runtime import load_runtime_config


def set_redact_contact_info(enabled: bool, path: Path | None = None) -> Path:
    """Write the contact-info redaction toggle to the local config.

    Args:
        enabled: True to redact email addresses and phone numbers.
        path: Optional config path. Defaults to the user data config.
    """

    target = path or (data_dir() / "config.toml")
    if target.exists():
        text = target.read_text(encoding="utf-8")
    else:
        text = DEFAULT_CONFIG_PATH.read_text(encoding="utf-8")
    updated = _set_privacy_flag(text, "redact_contact_info", enabled)
    target.write_text(updated, encoding="utf-8")
    return target


def set_cloud_speech(enabled: bool, path: Path | None = None) -> Path:
    """Write the labelled cloud-speech toggle. Default stays off."""

    target = path or (data_dir() / "config.toml")
    if target.exists():
        text = target.read_text(encoding="utf-8")
    else:
        text = DEFAULT_CONFIG_PATH.read_text(encoding="utf-8")
    updated = _set_section_flag(text, "speech", "cloud_speech", enabled)
    target.write_text(updated, encoding="utf-8")
    return target


def contact_info_enabled() -> bool:
    """Return the current contact-info redaction setting."""

    return load_runtime_config().redact_contact_info


def _set_section_flag(text: str, section: str, key: str, enabled: bool) -> str:
    lines = text.splitlines()
    rendered = f"{key} = {'true' if enabled else 'false'}"
    in_section = False
    replaced = False
    output: list[str] = []
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            if in_section and not replaced:
                output.append(rendered)
                replaced = True
            in_section = stripped == f"[{section}]"
        if in_section and (stripped.startswith(f"{key} ") or stripped.startswith(f"{key}=")):
            output.append(rendered)
            replaced = True
            continue
        output.append(line)
    if in_section and not replaced:
        output.append(rendered)
        replaced = True
    if not replaced:
        output.extend(["", f"[{section}]", rendered])
    return "\n".join(output) + "\n"


def _set_privacy_flag(text: str, key: str, enabled: bool) -> str:
    lines = text.splitlines()
    rendered = f"{key} = {'true' if enabled else 'false'}"
    in_privacy = False
    replaced = False
    output: list[str] = []
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            if in_privacy and not replaced:
                output.append(rendered)
                replaced = True
            in_privacy = stripped == "[privacy]"
        if in_privacy and (stripped.startswith(f"{key} ") or stripped.startswith(f"{key}=")):
            output.append(rendered)
            replaced = True
            continue
        output.append(line)
    if in_privacy and not replaced:
        output.append(rendered)
        replaced = True
    if not replaced:
        output.extend(["", "[privacy]", rendered])
    return "\n".join(output) + "\n"

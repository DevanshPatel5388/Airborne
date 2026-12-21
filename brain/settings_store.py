"""Read and write the user config.toml in the Airborne data folder."""

from __future__ import annotations

import tomllib
from pathlib import Path

from brain.config import DEFAULT_CONFIG_PATH, load_config
from brain.paths import data_dir


def user_config_path() -> Path:
    """Return %APPDATA%\\Airborne\\config.toml or the local equivalent."""

    return data_dir() / "config.toml"


def ensure_user_config() -> Path:
    """Copy the packaged defaults into the data folder on first run."""

    path = user_config_path()
    if not path.exists():
        path.write_text(DEFAULT_CONFIG_PATH.read_text(encoding="utf-8"), encoding="utf-8")
    return path


def read_user_values() -> dict[str, str]:
    """Return every config.toml setting as a string for the settings window."""

    path = ensure_user_config()
    with path.open("rb") as handle:
        raw = tomllib.load(handle)
    values: dict[str, str] = {}
    _flatten(raw, "", values)
    return values


def enable_free_providers(names: list[str]) -> Path:
    """Turn on the free providers whose keys were just stored."""

    values = read_user_values()
    current = [item.strip() for item in values.get("free.enabled", "").split(",") if item.strip()]
    for name in names:
        if name not in current:
            current.append(name)
    values["free.enabled"] = ", ".join(current)
    if current:
        values["provider.name"] = "router"
    return save_user_values(values)


def save_user_values(values: dict[str, str]) -> Path:
    """Validate and write settings to the user config.toml."""

    path = ensure_user_config()
    text = path.read_text(encoding="utf-8")
    known = read_user_values()
    for key, value in values.items():
        if key not in known:
            raise ValueError(f"unknown setting {key}")
        section, name = key.rsplit(".", 1)
        rendered = value
        if key == "free.enabled":
            names = [item.strip() for item in value.split(",") if item.strip()]
            rendered = "[" + ", ".join(f'"{item}"' for item in names) + "]"
            text = _replace_key(text, section, name, rendered)
            continue
        text = _replace_key(text, section, name, rendered)
    path.write_text(text, encoding="utf-8")
    load_config(path)
    return path


def _flatten(raw: dict[str, object], prefix: str, values: dict[str, str]) -> None:
    for key, value in raw.items():
        path = f"{prefix}.{key}" if prefix else str(key)
        if isinstance(value, dict):
            _flatten(value, path, values)
            continue
        if isinstance(value, list):
            values[path] = ", ".join(str(item) for item in value)
            continue
        if isinstance(value, bool):
            values[path] = "true" if value else "false"
            continue
        values[path] = str(value)


def _replace_key(text: str, section: str, name: str, value: str) -> str:
    lines = text.splitlines()
    current = ""
    rendered = _render(value)
    for index, line in enumerate(lines):
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            current = stripped[1:-1]
            continue
        if current == section and stripped.startswith(f"{name} "):
            lines[index] = f"{name} = {rendered}"
            return "\n".join(lines) + "\n"
    raise ValueError(f"setting {section}.{name} is missing from config.toml")


def _render(value: str) -> str:
    lowered = value.strip().lower()
    if lowered in {"true", "false"}:
        return lowered
    if value.strip().isdigit() or _is_float(value):
        return value.strip()
    if "," in value:
        items = [item.strip() for item in value.split(",") if item.strip()]
        if items and all(item.isdigit() for item in items):
            return "[" + ", ".join(items) + "]"
        inner = ", ".join(f'"{item}"' for item in items)
        return f"[{inner}]"
    if value.strip().startswith("["):
        return value.strip()
    if value.strip() == "":
        return '""'
    return f'"{value}"'


def _is_float(value: str) -> bool:
    try:
        float(value)
    except ValueError:
        return False
    return "." in value

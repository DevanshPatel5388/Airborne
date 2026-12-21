"""Local skills: record confirmed commands and replay them with no model call."""

from __future__ import annotations

import re
import tomllib
from pathlib import Path

from brain.paths import data_dir
from brain.privacy.patterns import find_sensitive_spans
from brain.safety.gate import classify

REMEMBER_RE = re.compile(
    r"^(?:keshav,?\s+)?remember this as\s+(.+)$",
    re.I,
)
PARAM_RE = re.compile(r"\{([a-zA-Z_][a-zA-Z0-9_]*)\}")
SIGN_IN_PAUSE = 'say "Please sign in yourself, then press resume"'


def skills_dir() -> Path:
    """Return the local skills folder."""

    path = data_dir() / "skills"
    path.mkdir(parents=True, exist_ok=True)
    return path


def skill_path(name: str) -> Path:
    """Return the TOML path for one skill name."""

    slug = re.sub(r"[^a-z0-9]+", "-", name.strip().lower()).strip("-")
    if not slug:
        raise ValueError("skill name is empty")
    return skills_dir() / f"{slug}.toml"


def save_skill(name: str, steps: list[str], *, params: list[str] | None = None) -> Path:
    """Save confirmed command steps. Secrets are replaced with a sign-in pause.

    Args:
        name: Skill name spoken by the user.
        steps: Confirmed command lines. Screenshots are never stored.
        params: Optional parameter names such as query.
    """

    cleaned = [_safe_step(step) for step in steps]
    if any(_contains_secret(step) for step in steps):
        raise ValueError("skills never store typed secrets")
    path = skill_path(name)
    lines = [
        f'name = "{name.strip()}"',
        "params = [" + ", ".join(f'"{item}"' for item in (params or _params_in(cleaned))) + "]",
        "steps = [",
    ]
    for step in cleaned:
        escaped = step.replace("\\", "\\\\").replace('"', '\\"')
        lines.append(f'  "{escaped}",')
    lines.append("]")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


def load_skill(name: str) -> dict[str, object]:
    """Load one skill by name."""

    path = skill_path(name)
    if not path.exists():
        raise FileNotFoundError(name)
    with path.open("rb") as handle:
        raw = tomllib.load(handle)
    return {
        "name": str(raw.get("name") or name),
        "params": [str(item) for item in raw.get("params") or []],
        "steps": [str(item) for item in raw.get("steps") or []],
    }


def list_skills() -> list[str]:
    """Return saved skill names."""

    names: list[str] = []
    for path in sorted(skills_dir().glob("*.toml")):
        with path.open("rb") as handle:
            raw = tomllib.load(handle)
        names.append(str(raw.get("name") or path.stem))
    return names


def delete_skill(name: str) -> None:
    """Delete one skill file."""

    path = skill_path(name)
    if path.exists():
        path.unlink()


def fill_skill(steps: list[str], spoken: str, params: list[str]) -> list[str]:
    """Fill ``{query}`` style parameters from the spoken request."""

    values = _spoken_values(spoken, params)
    filled: list[str] = []
    for step in steps:
        text = step
        for key, value in values.items():
            text = text.replace("{" + key + "}", value)
        filled.append(text)
    return filled


def replay_steps(steps: list[str]) -> list[tuple[str, str]]:
    """Classify every replayed step. A block stops the replay."""

    planned: list[tuple[str, str]] = []
    for step in steps:
        decision = classify(step)
        planned.append((step, decision.verdict))
        if decision.verdict == "block":
            break
    return planned


def remember_name(request: str) -> str | None:
    """Return the skill name from a remember request, else None."""

    match = REMEMBER_RE.match(request.strip().rstrip("."))
    if not match:
        return None
    return match.group(1).strip().strip('"')


def match_skill(request: str) -> dict[str, object] | None:
    """Return a skill when the spoken request names one."""

    lowered = request.strip().rstrip(".").lower()
    for name in list_skills():
        skill = load_skill(name)
        skill_name = str(skill["name"]).lower()
        if lowered == skill_name or lowered.startswith(skill_name + " "):
            return skill
    return None


def _safe_step(step: str) -> str:
    decision = classify(step)
    if decision.verdict == "block" and decision.category == "credentials":
        return SIGN_IN_PAUSE
    return step


def _contains_secret(step: str) -> bool:
    if not step.startswith("type "):
        return False
    payload = step.split(" ", 1)[1].strip().strip('"')
    if payload.startswith("{") and payload.endswith("}"):
        return False
    spans = find_sensitive_spans(payload, redact_contact_info=False)
    contact = {"email", "phone", "postal"}
    secret_kinds = {kind for _start, _end, kind in spans if kind not in contact}
    if secret_kinds:
        return True
    decision = classify(step)
    return decision.verdict == "block" and decision.category == "credentials"


def _params_in(steps: list[str]) -> list[str]:
    found: list[str] = []
    for step in steps:
        for name in PARAM_RE.findall(step):
            if name not in found:
                found.append(name)
    return found


def _spoken_values(spoken: str, params: list[str]) -> dict[str, str]:
    values: dict[str, str] = {}
    if "query" in params:
        match = re.search(r"\bfor\s+(.+)$", spoken.strip().rstrip("."), re.I)
        if match:
            values["query"] = match.group(1).strip().strip('"')
    return values

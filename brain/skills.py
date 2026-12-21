"""Local skills: record confirmed commands and replay them with no model call."""

from __future__ import annotations

import re
import tomllib
from pathlib import Path

from brain.paths import data_dir
from brain.planner.elements import ELEMENT_RE
from brain.privacy.patterns import find_sensitive_spans
from brain.privacy.types import AccessibleNode
from brain.safety.resolve_then_classify import resolve_then_classify

REMEMBER_RE = re.compile(
    r"^(?:keshav,?\s+)?remember this as\s+(.+)$",
    re.I,
)
PARAM_RE = re.compile(r"\{([a-zA-Z_][a-zA-Z0-9_]*)\}")
SIGN_IN_PAUSE = 'say "Please sign in yourself, then press resume"'
TARGET_RE = re.compile(
    r'^(click|double|right)\s+target\s+name="([^"]*)"(?:\s+role="([^"]*)")?'
    r'(?:\s+window="([^"]*)")?(?:\s+app="([^"]*)")?(?:\s+near=(\d+),(\d+))?\s*$',
    re.I,
)
NAMED_CLICK_RE = re.compile(
    r'^(click|double|right)(?:\s+\d+\s+\d+)?\s+"([^"]+)"\s*$',
    re.I,
)
RAW_CLICK_RE = re.compile(r"^(click|double|right)\s+\d+\s+\d+\s*$", re.I)
ASK_MISSING = 'say "I could not find that control. Please show me where it is."'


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


def save_skill(
    name: str,
    steps: list[str],
    *,
    params: list[str] | None = None,
    nodes: list[AccessibleNode] | None = None,
    window_title: str = "",
    app_name: str = "",
) -> Path:
    """Save confirmed command steps. Secrets are replaced with a sign-in pause.

    Args:
        name: Skill name spoken by the user.
        steps: Confirmed command lines. Screenshots are never stored.
        params: Optional parameter names such as query.
        nodes: Current element list used to store name descriptors.
        window_title: Window title at record time.
        app_name: App name at record time.
    """

    cleaned = [
        describe_step(
            _safe_step(step),
            nodes or [],
            window_title=window_title,
            app_name=app_name,
        )
        for step in steps
    ]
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


def replay_steps(
    steps: list[str],
    nodes: list[AccessibleNode] | None = None,
    *,
    window_title: str = "",
) -> list[tuple[str, str]]:
    """Re-resolve skill targets by name, then classify. A miss stops the replay."""

    planned: list[tuple[str, str]] = []
    current = nodes or []
    for step in steps:
        resolved = resolve_skill_step(step, current)
        if resolved is None:
            planned.append((ASK_MISSING, "confirm"))
            break
        decision = resolve_then_classify(
            resolved,
            current,
            window_title=window_title,
        )
        planned.append((decision.command, decision.decision.verdict))
        if decision.decision.verdict == "block":
            break
    return planned


def describe_step(
    step: str,
    nodes: list[AccessibleNode],
    *,
    window_title: str = "",
    app_name: str = "",
) -> str:
    """Replace a click with a name descriptor. Never store a session element ID."""

    resolved = resolve_then_classify(step, nodes, window_title=window_title).command
    named = NAMED_CLICK_RE.match(resolved)
    if named:
        verb = named.group(1)
        label = named.group(2)
        node = _node_named(nodes, label)
        if node is None:
            return resolved
        role = node.role
        near = ""
        if node.bounds is not None:
            near = f" near={node.bounds.x},{node.bounds.y}"
        window = f' window="{window_title}"' if window_title else ""
        app = f' app="{app_name}"' if app_name else ""
        role_bit = f' role="{role}"' if role else ""
        return f'{verb} target name="{label}"{role_bit}{window}{app}{near}'
    if ELEMENT_RE.search(step) or RAW_CLICK_RE.match(step.strip()):
        return ASK_MISSING
    return resolved


def resolve_skill_step(step: str, nodes: list[AccessibleNode]) -> str | None:
    """Turn a saved target descriptor back into a current click. None means ask."""

    target = TARGET_RE.match(step.strip())
    if target:
        node = _match_target(
            nodes,
            name=target.group(2),
            role=target.group(3) or "",
        )
        if node is None or node.bounds is None:
            return None
        x = node.bounds.x + max(0, node.bounds.w // 2)
        y = node.bounds.y + max(0, node.bounds.h // 2)
        return f'{target.group(1)} {x} {y} "{node.name}"'
    named = NAMED_CLICK_RE.match(step.strip())
    if named:
        if not nodes:
            return step
        node = _node_named(nodes, named.group(2))
        if node is None or node.bounds is None:
            return None
        x = node.bounds.x + max(0, node.bounds.w // 2)
        y = node.bounds.y + max(0, node.bounds.h // 2)
        return f'{named.group(1)} {x} {y} "{node.name}"'
    if ELEMENT_RE.search(step) or RAW_CLICK_RE.match(step.strip()):
        return None
    return step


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
    decision = resolve_then_classify(step).decision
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
    decision = resolve_then_classify(step).decision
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


def _node_named(nodes: list[AccessibleNode], name: str) -> AccessibleNode | None:
    wanted = name.strip().lower()
    for node in nodes:
        if node.name.strip().lower() == wanted and node.enabled:
            return node
    return None


def _match_target(
    nodes: list[AccessibleNode],
    *,
    name: str,
    role: str,
) -> AccessibleNode | None:
    named = _node_named(nodes, name)
    if named is None:
        return None
    if role and named.role.strip().lower() != role.strip().lower():
        for node in nodes:
            if (
                node.name.strip().lower() == name.strip().lower()
                and node.role.strip().lower() == role.strip().lower()
                and node.enabled
            ):
                return node
        return None
    return named

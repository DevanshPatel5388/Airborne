"""Protocol files for Milestone 1."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_protocol_version_is_one() -> None:
    assert (ROOT / "protocol" / "VERSION").read_text(encoding="utf-8").strip() == "1"


def test_schema_lists_core_message_types() -> None:
    schema = json.loads((ROOT / "protocol" / "schema.json").read_text(encoding="utf-8"))
    types = set(schema["properties"]["type"]["enum"])
    for required in ("hello", "pause", "resume", "frame", "command", "state", "stop"):
        assert required in types
    states = schema["$defs"]["state"]["properties"]["name"]["enum"]
    assert states == ["idle", "listening", "thinking", "working", "paused", "error", "done"]

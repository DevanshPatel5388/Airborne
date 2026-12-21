"""Skill replay uses no model, and a missing target stops."""

from brain.audit import AuditLog
from brain.logs import search_logs
from brain.privacy.types import AccessibleNode, Rect
from brain.skills import save_skill

from airborne_shell.skills_ui import play_skill


def test_skill_replay_missing_target_asks(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    save_skill("save note", ['click target name="Save" role="Button"'])
    planned = play_skill("save note", [])
    assert planned
    assert "could not find" in planned[-1][0]
    assert planned[-1][1] == "confirm"


def test_skill_replay_matches_live_name(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    save_skill("save note", ['click target name="Save" role="Button"'])
    nodes = [
        AccessibleNode(role="Button", name="Save", bounds=Rect(10, 10, 20, 10), element_id=1)
    ]
    planned = play_skill("save note", nodes)
    assert planned[0][0].startswith("click ")
    assert planned[0][1] == "safe"
    from airborne_shell.runtime import ShellRuntime

    runtime = ShellRuntime()
    runtime.last_nodes = nodes
    runtime.executor.nodes = nodes
    play_skill("save note", nodes, runtime)
    assert runtime.executor.actions


def test_log_search_finds_sent_payload(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    AuditLog().record("planner", "open notepad")
    hits = search_logs("notepad")
    assert any("notepad" in line for line in hits)

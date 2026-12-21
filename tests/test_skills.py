"""Skill record, replay, parameters, gate blocks, and secret refusal."""

import pytest
from brain.providers.mock import MockProvider
from brain.session import Session
from brain.skills import load_skill, save_skill


def test_record_and_replay_without_a_model_call() -> None:
    provider = MockProvider()
    session = Session(provider)
    session.run("open Notepad and type hello there")
    remembered = session.run("Keshav, remember this as open my timesheet")
    assert remembered[0][0] == 'say "Remembered open my timesheet."'
    replayed = session.run("open my timesheet")
    assert [line for line, _verdict in replayed] == [
        'open "Notepad"',
        'type "hello there"',
    ]
    assert provider.payloads == []
    skill = load_skill("open my timesheet")
    assert skill["steps"] == ['open "Notepad"', 'type "hello there"']


def test_skill_parameter_fill_from_voice() -> None:
    save_skill(
        "search jobs",
        ["press ctrl+l", 'type "{query}"', "press enter"],
        params=["query"],
    )
    provider = MockProvider()
    commands = Session(provider).run("search jobs for plumber")
    assert 'type "plumber"' in [line for line, _verdict in commands]
    assert provider.payloads == []


def test_gate_block_stops_skill_replay() -> None:
    save_skill("danger", ['click "Next"', "run powershell Get-Process", 'click "OK"'])
    commands = Session(MockProvider()).run("danger")
    assert commands[-1] == ("run powershell Get-Process", "block")
    assert 'click "OK"' not in [line for line, _verdict in commands]


def test_skills_refuse_to_save_secrets() -> None:
    with pytest.raises(ValueError, match="secrets"):
        save_skill("login", ['type "Tr0ub4dor&3"'])


def test_password_step_becomes_sign_in_pause_when_forced() -> None:
    from brain.skills import SIGN_IN_PAUSE, _safe_step

    assert _safe_step('type "hunter2"') == SIGN_IN_PAUSE

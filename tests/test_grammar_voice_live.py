"""Grammar, free demo planner, voice helpers, and live talk."""

from brain.live import LiveSession
from brain.planner.grammar import parse_line
from brain.planner.instant import parse_instant
from brain.providers.demo import DemoProvider, plan_demo
from brain.session import Session

from airborne_shell.voice import VoiceSession


def test_grammar_accepts_full_command_lines() -> None:
    assert parse_line("click 10 20") is not None
    assert parse_line("drag 1 2 3 4") is not None
    assert parse_line("wait 250") is not None
    assert parse_line("not-a-command") is None


def test_instant_grammar_covers_basic_desktop_commands() -> None:
    assert parse_instant("double click") == ["double"]
    assert parse_instant("right click") == ["right"]
    assert parse_instant("again")[0].startswith("scroll")
    assert parse_instant("wait 2") == ["wait 2000"]


def test_demo_planner_needs_no_key_or_network() -> None:
    provider = DemoProvider()
    reply = plan_demo("scroll down")
    assert "scroll" in reply
    session = Session(provider)
    commands = session.run("scroll down")
    assert commands[0][0].startswith("scroll")


def test_live_talk_stop_pauses_without_cloud_speech() -> None:
    live = LiveSession(Session(DemoProvider()))
    live.start()
    turn = live.hear(text="stop")
    assert turn.transcript == "stop"
    assert live.pause.paused()


def test_voice_session_transcribes_empty_audio() -> None:
    voice = VoiceSession()
    voice.start()
    voice.add(b"")
    assert voice.stop() == b""
    assert voice.transcribe(b"") == ""

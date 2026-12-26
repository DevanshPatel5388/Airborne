"""Windows: `open "Name"` for a client that can (capability `open`), and a
Background session that moves to the opened app (capability `follow`).

One app at a time is seen and acted in: the client says which one in the
result of the open, before it sends any picture of it. No model, no OS input.
"""

import asyncio

import pytest

from airborne.brain.prompt import BACKGROUND_HINT, FOLLOW_HINT, system_prompt
from brain_host import as_brain_host
from test_background_recovery import planner
from test_server import ack, client, send, until


def test_the_prompt_offers_open_only_to_a_client_that_can():
    plain = system_prompt("pixels", app_client=True, platform="windows")
    assert 'open "Name"' not in plain and "Press win to open Start" in plain
    able = system_prompt("pixels", app_client=True, platform="windows", can_open=True)
    assert 'open "Name"' in able and "to open Start" not in able
    assert "mailto" not in able and "cmd+" not in able and "copy X Y" not in able
    assert 'open "Name"' not in system_prompt("pixels", app_client=True, platform="windows", can_open=True, guide=True)


def run(monkeypatch, caps, observed, mode="background"):
    as_brain_host(monkeypatch, "windows")
    seen = []
    planner(monkeypatch, [['open "Notepad"'], ['done "ok"']], seen)

    async def go():
        async with client(mode, platform="windows", capabilities=caps) as (ws, s):
            s.cfg.provider = "openrouter:test/planner"
            await send(ws, "input.text.append", text="open Notepad please and look at it")
            first = (await until(ws, "computer.commands"))["cmds"][0]
            assert first["line"] == 'open "Notepad"'
            result = dict(cmd_id=first["cmd_id"], at=1, ok=True, observed=observed)
            await send(ws, "computer.command.results", results=[result])
            last = (await until(ws, "computer.commands"))["cmds"][0]
            await ack(ws, last)
            await until(ws, "task.updated", state="done")
            return s.target_app, s.capture_mode

    return asyncio.run(go()), seen


def test_open_moves_the_session_and_says_so(monkeypatch):
    observed = {"via": "open", "open": "app", "target_app": "Notepad"}
    (app, capture), seen = run(monkeypatch, ["ax.elements", "open", "follow"], observed)
    assert (app, capture) == ("Notepad", "app")
    assert FOLLOW_HINT in seen[0][1] and BACKGROUND_HINT not in seen[0][1]
    assert "now shows that app and nothing else" in seen[1][1]
    assert "stays behind the window in front" not in seen[1][1]


@pytest.mark.parametrize(
    "caps, name",
    [(["open"], "Notepad"), (["open", "follow"], "bad\nname"), (["open", "follow"], 7), (["open", "follow"], "")],
)
def test_only_a_following_client_with_a_plain_name_moves_it(monkeypatch, caps, name):
    (app, _), _ = run(monkeypatch, caps, {"via": "open", "open": "app", "target_app": name})
    assert app != name


def test_the_demo_model_never_acts_in_the_users_real_apps(monkeypatch):
    async def go():
        async with client("background", platform="windows", capabilities=["open", "follow"], target_app="Notepad") as (
            ws,
            s,
        ):
            assert not s.scripted_ok("background") and s.scripted_ok("dry-run")
            monkeypatch.setenv("AIRBORNE_FAKE_SCRIPT_FILE", "a-test.txt")
            assert s.scripted_ok("background")

    monkeypatch.delenv("AIRBORNE_FAKE_SCRIPT_FILE", raising=False)
    asyncio.run(go())

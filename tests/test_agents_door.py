"""Other agents (MCP) and the Windows app: the app decides what runs, and an
agent never reaches the screen or the input. No model, no OS input."""

import asyncio
import json

import pytest

import airborne.mcp as mcp_mod
from airborne.server.agents import Agents, door


class Tasks:
    def list(self):
        return []


class FakeSession:
    def __init__(self, *capabilities):
        self.capabilities, self.sent, self.tasks = set(capabilities), [], Tasks()

    async def emit(self, kind, **data):
        self.sent.append((kind, data))


def test_only_an_app_that_says_so_has_a_door():
    assert (door(FakeSession("agents")), door(FakeSession("agents.off")), door(FakeSession())) == ("on", "off", None)


def test_off_refuses_every_request():
    async def go():
        for op in ("run_task", "observe", "tasks", "stop", "act"):
            with pytest.raises(ValueError, match="Settings > Agents"):
                await Agents().call(FakeSession("agents.off"), op)

    asyncio.run(go())


@pytest.mark.parametrize("mode", ["drive", "background", "guide"])
def test_an_agent_cannot_pick_an_acting_mode(mode):
    with pytest.raises(ValueError, match="the user picks the mode"):
        asyncio.run(Agents().call(FakeSession("agents"), "run_task", text="x", mode=mode, provider=None))


def test_the_app_answers_a_request_once_and_a_refusal_is_an_error():
    async def go(reply):
        agents, s = Agents(), FakeSession("agents")
        work = asyncio.create_task(agents.call(s, "run_task", text=" open notepad ", mode="dry-run"))
        await asyncio.sleep(0)
        kind, d = s.sent[0]
        assert kind == "agent.request" and (d["op"], d["text"], d["mode"]) == ("run", "open notepad", "dry-run")
        agents.reply({"request_id": "someone-else", "task_id": 1})
        agents.reply({"request_id": d["request_id"], **reply})
        agents.reply({"request_id": d["request_id"], "task_id": 99})
        result = await work
        assert not agents.waiting
        return result

    assert asyncio.run(go({"task_id": 7}))["task_id"] == 7
    with pytest.raises(ValueError, match="paused"):
        asyncio.run(go({"error": "Airborne is paused."}))


@pytest.mark.parametrize("answer, why", [(None, "Airborne is not open"), ({"offline": True}, "Settings > Agents")])
def test_the_apps_entry_never_falls_back_to_its_own_capture(monkeypatch, tmp_path, answer, why):
    """No app, or an app between tasks that keeps its door shut."""

    async def go():
        async def reply(reader, writer):
            await reader.readline()
            writer.write(json.dumps(answer).encode() + b"\n")
            await writer.drain()
            writer.close()

        async with await asyncio.start_server(reply, "127.0.0.1", 0) as s:
            end = {"port": s.sockets[0].getsockname()[1], "token": "t"}
            if answer:
                (tmp_path / "control-8767").write_text(json.dumps(end))  # the app took a later port
            await mcp_mod.Bridge().call("observe")

    monkeypatch.setattr(mcp_mod, "socket_path", lambda port: tmp_path / f"control-{port}")
    monkeypatch.setattr(mcp_mod.sys, "platform", "win32")
    monkeypatch.setenv("AIRBORNE_MCP_APP_ONLY", "1")
    monkeypatch.delenv("AIRBORNE_PORT", raising=False)
    monkeypatch.setattr(mcp_mod, "Session", None)
    with pytest.raises(ValueError, match=why):
        asyncio.run(go())

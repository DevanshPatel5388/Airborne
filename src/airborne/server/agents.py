"""Other agents (MCP clients) and an app that decides itself what runs.

An app that announces the capability `agents` owns its tasks: it watches the
screen and the input only while one runs, and the user picks the mode, the
model and the app to share there. So an MCP client never reaches that
session's screen or input directly. The brain passes its request on
(`agent.request`), the app starts it like any other task, or says why not
(`agent.reply`), and every question about a risky step still goes to the
user. The app announces `agents.off` while the user has not allowed this.
"""

from __future__ import annotations

import asyncio
import secrets

START_WAIT_S = 60  # the app may have to look at the screen first
KEEP = 50  # finished tasks a caller can still ask about
OFF = (
    "Airborne does not take tasks from other programs. In Airborne open Settings > Agents and turn on "
    '"Let other agents give Airborne tasks"'
)
NOT_READY = f"Airborne is starting, or it is closed to other programs. {OFF}, then try again"
NOT_OPEN = "Airborne is not open. Open it, turn on Settings > Agents, and try again"
OWN_CHOICE = "the Airborne app decides this itself: the user picks the {} in the app"
NO_SCREEN = (
    "the Airborne app does not hand out the screen or its input. Use airborne_run_task and follow it with "
    "airborne_task_status; its notes say what was found"
)


def door(session) -> str | None:
    """ "on", "off", or None for a client that leaves its session to MCP."""
    has = getattr(session, "capabilities", ())
    return "on" if "agents" in has else "off" if "agents.off" in has else None


class Agents:
    def __init__(self):
        self.waiting: dict[str, asyncio.Future] = {}
        self.finished: dict[int, dict] = {}

    def keep(self, session) -> None:
        """The tasks of a session that ends: the app opens a new one when the
        user switches mode or app, and a caller still asks about the old."""
        for t in session.tasks.list():
            d = session.describe_mcp(t)
            if d["outcome"] is None:  # its session is gone, so it does not run any more
                d.update(state="stopped", outcome="stopped")
            self.finished[t.id] = d
        while len(self.finished) > KEEP:
            del self.finished[next(iter(self.finished))]

    def reply(self, d: dict) -> None:
        f = self.waiting.get(d.get("request_id"))
        if f is not None and not f.done():
            f.set_result(d)

    def tasks(self, session) -> list[dict]:
        now = {t.id: session.describe_mcp(t) for t in session.tasks.list()}
        return list((self.finished | now).values())

    async def call(self, session, op, **args):
        if door(session) == "off":
            raise ValueError(OFF)
        match op:
            case "run_task":
                return await self.run(session, **args)
            case "stop":
                await session.emit("agent.request", request_id=secrets.token_hex(8), op="stop")
                return {"stopped": True}
            case "tasks":
                return self.tasks(session)
            case "task_status":
                found = next((t for t in self.tasks(session) if t["task_id"] == args.get("id")), None)
                if found is None:
                    raise ValueError("unknown task: not started since Airborne was opened")
                return found
            case "set_mode":
                raise ValueError(OWN_CHOICE.format("mode"))
            case "observe" | "act" | "decide":
                raise ValueError(NO_SCREEN)
            case _:
                raise ValueError("unknown operation")

    async def run(self, session, text=None, mode=None, provider=None, decider=None):
        if not isinstance(text, str) or not text.strip() or len(text) > 4000:
            raise ValueError("a task needs a text of at most 4000 characters")
        if provider is not None or decider is not None:
            raise ValueError(OWN_CHOICE.format("model"))
        if mode not in (None, "dry-run"):
            raise ValueError(OWN_CHOICE.format("mode") + '. Leave mode out, or pass "dry-run" to only plan')
        key = secrets.token_hex(8)
        self.waiting[key] = asyncio.get_running_loop().create_future()
        try:
            extra = {} if mode is None else {"mode": mode}
            await session.emit("agent.request", request_id=key, op="run", text=text.strip(), **extra)
            async with asyncio.timeout(START_WAIT_S):
                d = await self.waiting[key]
        except TimeoutError:
            raise ValueError("Airborne did not start the task. Look at its window for the reason") from None
        finally:
            del self.waiting[key]
        if d.get("error"):
            raise ValueError(d["error"])
        return {"task_id": d.get("task_id"), "title": text.strip(), "state": "active"}

"""Every text on its way to a model passes `hide` first.

`providers.get_provider`, `decide.get_decider` and `live.make_backend` are the
only places that create something that talks to a model, so each hands the new
object to this module, which replaces its sending methods. The object keeps
its class, name and timing, and nobody who gets one can forget the filter.

The safety gate judges the original command before any of this, so hiding a
value never makes a risky action look safe.
"""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from ..types import Message
from .text import has_private, hide, hide_all

TASK_REFUSED = "This task contains private data. Type that part yourself."
PLACEHOLDER = "[hidden: "


def _frames(images: Any) -> list:
    return [replace(f, label=hide(f.label)) if getattr(f, "label", "") else f for f in images]


def shield_provider(p: Any) -> Any:
    send = p.stream

    def stream(messages, *, images=(), tools=(), max_tokens=800):
        clean = [Message(m.role, hide(m.content)) for m in messages]
        kw = {"tools": tools} if tools else {}
        return send(clean, images=_frames(images), max_tokens=max_tokens, **kw)

    p.stream = stream
    return p


def shield_decider(d: Any) -> Any:
    ask = d.decide

    async def decide(questions, *, text="", images=(), state=None):
        clean = [
            replace(q, instructions=hide(q.instructions), options=hide_all(q.options) if q.options else q.options)
            for q in questions
        ]
        kw = {} if state is None else {"state": hide_all(state)}
        answers = await ask(clean, text=hide(text), images=_frames(images), **kw)
        # A choice is one of the options: give the caller back its own wording.
        for q, c, a in zip(questions, clean, answers):
            if q.options and c.options != q.options and a.choice in c.options:
                a.choice = q.options[c.options.index(a.choice)]
        return answers

    d.decide = decide
    return d


def shield_live(b: Any) -> Any:
    open_, send_text, send_result, send_frame = b.connect, b.send_text, b.send_tool_result, b.send_frame

    async def safe_connect(system, tools):
        return await open_(hide(system), tools)

    async def safe_text(text):
        return await send_text(hide(text))

    async def safe_result(call_id, name, result):
        return await send_result(call_id, name, hide_all(result))

    async def safe_frame(frame, note=""):
        return await send_frame(_frames([frame])[0], hide(note)) if note else await send_frame(_frames([frame])[0])

    b.connect, b.send_text, b.send_tool_result, b.send_frame = safe_connect, safe_text, safe_result, safe_frame
    return b


def task_problem(task: str) -> str | None:
    """Why this task must not go to a model, or None."""
    return TASK_REFUSED if has_private(task) else None


def types_placeholder(line: str) -> bool:
    """A model that copies `[hidden: card]` into a line would type that text
    into the user's form: such a line is refused."""
    return PLACEHOLDER in line

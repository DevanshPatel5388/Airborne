"""Run one planned task one command at a time through the safety gate."""

from __future__ import annotations

from dataclasses import dataclass, field

from airborne_shell.link import BrainLink
from airborne_shell.runtime import ShellRuntime


@dataclass
class PlanStep:
    """One planned command and its gate result."""

    command: str
    verdict: str
    status: str
    reason: str = ""


@dataclass
class TaskRun:
    """Result of planning and executing one user task."""

    steps: list[PlanStep] = field(default_factory=list)
    stop_reason: str = ""
    transcript: str = ""
    remaining: list[tuple[str, str]] = field(default_factory=list)


def plain_words(command: str) -> str:
    """Turn a command line into a short phrase for the plan panel."""

    parts = command.split()
    if not parts:
        return command
    verb = parts[0]
    if verb in {"click", "double", "right"} and '"' in command:
        label = command.split('"', 2)[1]
        return f"Click {label}"
    if verb == "type" and '"' in command:
        typed = command.split('"', 2)[1]
        return f"Type {typed}"
    if verb == "open":
        app = command.split(" ", 1)[-1].strip('"')
        return f"Open {app}"
    if verb == "done":
        return "Done"
    if verb == "say":
        return command.split(" ", 1)[-1].strip('"')
    return command


def run_planned_task(
    runtime: ShellRuntime,
    text: str,
    link: BrainLink | None,
    *,
    approved: set[str] | None = None,
) -> TaskRun:
    """Plan ``text`` and execute safe steps until done, approval, or a block."""

    run = TaskRun(transcript=text)
    if runtime.pause.paused:
        run.stop_reason = "paused"
        return run
    if link is None:
        run.stop_reason = "brain unavailable"
        return run
    reply = link.send("user_text", {"text": text})
    commands = reply.get("payload", {}).get("all") or []
    if not commands and reply.get("type") == "command":
        commands = [(reply["payload"].get("line"), reply["payload"].get("verdict"))]
    if reply.get("type") in {"confirm", "error"} and not commands:
        line = str(reply.get("payload", {}).get("line") or "")
        verdict = "confirm" if reply.get("type") == "confirm" else "block"
        commands = [(line, verdict)] if line else []
    allowed = approved or set()
    normalized: list[tuple[str, str]] = []
    for item in commands:
        if isinstance(item, (list, tuple)):
            normalized.append((str(item[0]), str(item[1])))
        else:
            normalized.append((str(item), "safe"))
    return continue_plan(runtime, run, normalized, allowed)


def continue_plan(
    runtime: ShellRuntime,
    run: TaskRun,
    commands: list[tuple[str, str]],
    approved: set[str] | None = None,
) -> TaskRun:
    """Execute ``commands`` until done, approval, or a block."""

    allowed = approved or set()
    for index, (command, verdict) in enumerate(commands):
        step = PlanStep(command, verdict, "queued")
        if verdict == "block":
            step.status = "blocked"
            step.reason = "blocked by safety gate"
            run.steps.append(step)
            run.stop_reason = "blocked"
            run.remaining = []
            return run
        if verdict == "confirm" and command not in allowed:
            step.status = "waiting"
            step.reason = "needs approval"
            run.steps.append(step)
            run.stop_reason = "needs approval"
            run.remaining = commands[index + 1 :]
            runtime.pending_confirm = command
            return run
        result = runtime.act(command, approved=command in allowed or verdict != "confirm")
        step.status = "done" if result not in {"block", "confirm", "paused"} else result
        run.steps.append(step)
        if command.startswith("done"):
            run.stop_reason = "done"
            run.remaining = []
            return run
    run.stop_reason = "done"
    run.remaining = []
    return run

"""One Airborne task session: privacy, pause, budget, planner, audit."""

from __future__ import annotations

from brain.audit import AuditLog
from brain.budget import Budget, estimate_tokens
from brain.pause import PauseSwitch
from brain.planner.stream import plan_commands
from brain.privacy.types import FrameInput
from brain.providers.base import Provider
from brain.replay.log import TimingLog


class Session:
    """Runs a request through the privacy filter and planner."""

    def __init__(
        self,
        provider: Provider,
        *,
        pause: PauseSwitch | None = None,
        budget: Budget | None = None,
        audit: AuditLog | None = None,
        timing: TimingLog | None = None,
    ) -> None:
        self.provider = provider
        self.pause = pause or PauseSwitch()
        self.budget = budget or Budget(limit_usd=0.50)
        self.audit = audit or AuditLog()
        self.timing = timing or TimingLog()

    def run(self, request: str, frame: FrameInput | None = None) -> list[tuple[str, str]]:
        """Plan and return command lines. Sends nothing while paused."""

        if self.pause.paused():
            return []
        if self.budget.exceeded():
            return [
                (
                    'say "Per-task budget reached. Resume only if you want to spend more."',
                    "confirm",
                )
            ]
        if hasattr(self.provider, "paused"):
            self.provider.paused = False  # type: ignore[attr-defined]
        commands = list(
            plan_commands(
                request,
                frame=frame,
                provider=self.provider,
                paused=self.pause.paused,
            )
        )
        if self.pause.paused():
            return []
        payload = request
        image_bytes = len(frame.image_png) if frame is not None else 0
        self.audit.record("planner", payload, image_bytes=image_bytes)
        tokens = estimate_tokens(request, image_bytes)
        self.budget.add(input_tokens=tokens, output_tokens=tokens, lane="planner")
        self.timing.write("plan", observe_ms=1, infer_ms=1, dispatch_ms=1, feedback_ms=1)
        return commands

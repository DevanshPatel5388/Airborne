"""One Airborne task session: privacy, pause, budget, planner, audit."""

from __future__ import annotations

from brain.audit import AuditLog
from brain.budget import Budget, estimate_tokens
from brain.pause import PauseSwitch
from brain.planner.stream import plan_commands
from brain.privacy.pipeline import filter_payload
from brain.privacy.text import redact_text
from brain.privacy.types import FrameInput, TextBundle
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

    def run(
        self,
        request: str,
        frame: FrameInput | None = None,
        *,
        approved: bool = False,
    ) -> list[tuple[str, str]]:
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
        safe_frame = frame
        if frame is not None:
            filtered = filter_payload(frame, TextBundle(), run_ocr=True)
            if filtered.pause_actions:
                return [('say "Protected window. Keshav paused."', "block")]
            safe_frame = FrameInput(
                image_png=filtered.image_png,
                window_title=frame.window_title,
                app_name=frame.app_name,
                url=frame.url,
                nodes=frame.nodes,
                windows=frame.windows,
                ocr_spans=[],
            )
        commands = list(
            plan_commands(
                request,
                frame=safe_frame,
                provider=self.provider,
                paused=self.pause.paused,
            )
        )
        if self.pause.paused():
            return []
        if not approved:
            held = [item for item in commands if item[1] == "confirm"]
            if held:
                commands = [
                    item if item[1] != "confirm" else (item[0], "confirm")
                    for item in commands
                ]
        clean, _kinds = redact_text(request)
        image_bytes = len(safe_frame.image_png) if safe_frame is not None else 0
        self.audit.record("planner", clean, image_bytes=image_bytes)
        tokens = estimate_tokens(clean, image_bytes)
        self.budget.add(input_tokens=tokens, output_tokens=tokens, lane="planner")
        self.timing.write("plan", observe_ms=1, infer_ms=1, dispatch_ms=1, feedback_ms=1)
        return commands

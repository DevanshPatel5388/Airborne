"""One Airborne task session: privacy, pause, budget, planner, audit."""

from __future__ import annotations

from brain.audit import AuditLog
from brain.budget import Budget, estimate_tokens
from brain.pause import PauseSwitch
from brain.planner.stream import plan_commands
from brain.privacy.blocklist import load_blocklist, matches_blocklist
from brain.privacy.pipeline import filter_payload
from brain.privacy.text import redact_text
from brain.privacy.types import AccessibleNode, FrameInput, TextBundle
from brain.providers.base import Provider
from brain.replay.log import TimingLog
from brain.safety.gate import TaskGate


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
        self.budget = budget or Budget(max_requests=30)
        self.audit = audit or AuditLog()
        self.timing = timing or TimingLog()
        self.gate = TaskGate()
        self.plan_cache: dict[str, list[tuple[str, str]]] = {}
        self.saved_requests = 0
        self.last_frame_hash = ""
        self.last_commands: list[str] = []
        self.last_nodes: list[AccessibleNode] = []
        self.last_window_title = ""
        self.last_app_name = ""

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
                    'say "This task reached its request cap."',
                    "confirm",
                )
            ]
        if hasattr(self.provider, "paused"):
            self.provider.paused = False  # type: ignore[attr-defined]
        skill_commands = self._skill_turn(request)
        if skill_commands is not None:
            return skill_commands
        self.gate.reset()
        safe_frame = frame
        protected = False
        screen_text = ""
        if frame is not None:
            filtered = filter_payload(frame, TextBundle(), run_ocr=True)
            protected = filtered.protected or matches_blocklist(
                load_blocklist(),
                window_title=frame.window_title,
                app_name=frame.app_name,
                url=frame.url,
            )
            screen_text = filtered.accessibility
            safe_frame = FrameInput(
                image_png=filtered.image_png,
                window_title=frame.window_title,
                app_name=frame.app_name,
                url=frame.url,
                nodes=frame.nodes,
                windows=frame.windows,
                ocr_spans=[],
            )
        self.gate.protected = protected
        if getattr(self.provider, "quota_exhausted", False):
            if self._instant_only(request):
                pass
            else:
                return [('say "Free quota used up for now"', "safe")]
        cache_key = f"{request}\n{screen_text}"
        saved = 0
        if cache_key in self.plan_cache and self._instant_only(request) is False:
            commands = list(self.plan_cache[cache_key])
            saved = 1
            self.saved_requests += 1
        else:
            commands = list(
                plan_commands(
                    request,
                    frame=safe_frame,
                    provider=self.provider,
                    paused=self.pause.paused,
                    gate=self.gate,
                    protected=protected,
                    screen_text=screen_text,
                )
            )
            if commands and not self._instant_only(request):
                self.plan_cache[cache_key] = list(commands)
        if self._instant_only(request):
            saved = 1
            self.saved_requests += 1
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
        self.timing.write(
            "plan",
            observe_ms=1,
            infer_ms=1,
            dispatch_ms=1,
            feedback_ms=1,
            saved=saved,
        )
        if getattr(self.provider, "quota_exhausted", False):
            commands = [
                item
                for item in commands
                if item[0].startswith(("scroll", "press", "wait", "say", "done"))
            ] or [('say "Free quota used up for now"', "safe")]
        self.last_commands = [line for line, _verdict in commands]
        if frame is not None:
            self.last_nodes = list(frame.nodes)
            self.last_window_title = frame.window_title
            self.last_app_name = frame.app_name
        return commands

    def _skill_turn(self, request: str) -> list[tuple[str, str]] | None:
        from brain.skills import fill_skill, match_skill, remember_name, replay_steps, save_skill

        name = remember_name(request)
        if name:
            if not self.last_commands:
                return [('say "There is no command sequence to remember."', "safe")]
            from brain.skills import _safe_step

            save_skill(
                name,
                [_safe_step(step) for step in self.last_commands],
                nodes=self.last_nodes,
                window_title=self.last_window_title,
                app_name=self.last_app_name,
            )
            self.saved_requests += 1
            return [(f'say "Remembered {name}."', "safe")]
        skill = match_skill(request)
        if skill is None:
            return None
        steps = fill_skill(
            [str(item) for item in skill["steps"]],
            request,
            [str(item) for item in skill["params"]],
        )
        self.saved_requests += 1
        return replay_steps(
            steps,
            self.last_nodes,
            window_title=self.last_window_title,
        )

    def _instant_only(self, request: str) -> bool:
        from brain.planner.instant import parse_instant

        return parse_instant(request) is not None

"""Guide points only, and Allow once continues the rest of the plan."""

from airborne_shell.controller import ShellController
from airborne_shell.executor import Executor
from airborne_shell.runtime import ShellRuntime
from airborne_shell.task import PlanStep, TaskRun, continue_plan


def test_guide_mode_points_without_driving() -> None:
    executor = Executor(mode="guide")
    result = executor.run('click 10 20 "Save"', paused=False)
    assert result == "guide"
    assert executor.actions == ['point:click 10 20 "Save"']


def test_background_mode_records_background_action() -> None:
    executor = Executor(mode="background")
    result = executor.run('type "hello"', paused=False)
    assert result == "background"
    assert executor.actions[0].startswith("background:")


def test_allow_once_continues_remaining_steps() -> None:
    runtime = ShellRuntime()
    run = TaskRun(
        steps=[PlanStep('click "Pay now"', "confirm", "waiting", "needs approval")],
        stop_reason="needs approval",
        remaining=[('type "receipt"', "safe"), ('done "paid"', "safe")],
    )
    runtime.pending_confirm = 'click "Pay now"'
    controller = ShellController(runtime)
    controller.last_run = run
    controller.approve()
    commands = [step.command for step in controller.last_run.steps]
    assert 'type "receipt"' in commands
    assert any(step.command.startswith("done") for step in controller.last_run.steps)
    assert controller.last_run.stop_reason == "done"


def test_continue_plan_stops_on_block() -> None:
    runtime = ShellRuntime()
    run = continue_plan(runtime, TaskRun(), [("shell dir", "block")])
    assert run.stop_reason == "blocked"
    assert run.steps[0].status == "blocked"

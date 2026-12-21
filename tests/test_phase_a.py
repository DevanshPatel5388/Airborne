"""Core loop: scripted plan, gate decisions, and a mocked Gemini planner."""

import httpx
from brain.net.egress import EgressGuard
from brain.privacy.types import AccessibleNode, FrameInput, Rect
from brain.providers.gemini_client import GeminiProvider
from brain.providers.mock import MockProvider
from brain.session import Session
from tests.helpers import png_bytes

from airborne_shell.brain_host import BrainHost
from airborne_shell.link import BrainLink
from airborne_shell.runtime import ShellRuntime
from airborne_shell.task import plain_words, run_planned_task


def _tree() -> list[AccessibleNode]:
    return [
        AccessibleNode(
            role="Edit",
            name="Text Editor",
            bounds=Rect(10, 10, 200, 80),
            element_id=1,
        ),
        AccessibleNode(
            role="Button",
            name="Save",
            bounds=Rect(20, 100, 40, 16),
            element_id=2,
        ),
    ]


def test_scripted_three_step_plan_order_gate_and_done(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    provider = MockProvider(
        reply='click element:1\ntype "hello notepad"\nclick element:2\ndone "saved"\n'
    )
    session = Session(provider)
    session.pause.resume()
    host = BrainHost()
    host.server, host.token, host.port = __import__(
        "brain.serve", fromlist=["start_brain"]
    ).start_brain(session=session)
    (tmp_path / "session.token").write_text(host.token, encoding="utf-8")
    (tmp_path / "session.port").write_text(str(host.port), encoding="utf-8")
    runtime = ShellRuntime()
    runtime.last_nodes = _tree()
    runtime.executor.nodes = _tree()
    runtime.last_window_title = "Untitled - Notepad"
    frame = FrameInput(
        image_png=png_bytes(),
        window_title="Untitled - Notepad",
        app_name="notepad",
        nodes=_tree(),
        ocr_spans=[],
    )
    host.server.last_frame = frame
    link = BrainLink("127.0.0.1", host.port, host.token)
    assert link.open()["type"] == "hello_ok"
    try:
        planned = run_planned_task(runtime, "write hello in the editor and save it", link)
    finally:
        link.close()
        host.stop()
    commands = [step.command for step in planned.steps]
    assert commands[0].startswith("click ")
    assert 'type "hello notepad"' in commands
    assert any(step.command.startswith("done") for step in planned.steps)
    assert [step.verdict for step in planned.steps] == ["safe", "safe", "safe", "safe"]
    assert planned.stop_reason == "done"
    assert runtime.executor.actions


def test_confirm_step_stops_the_plan(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    provider = MockProvider(reply='click "Save"\nclick "Pay now"\ndone "paid"\n')
    from brain.serve import start_brain

    session = Session(provider)
    session.pause.resume()
    server, token, port = start_brain(session=session)
    runtime = ShellRuntime()
    runtime.last_nodes = _tree()
    runtime.executor.nodes = _tree()
    link = BrainLink("127.0.0.1", port, token)
    link.open()
    try:
        planned = run_planned_task(runtime, "pay the invoice", link)
    finally:
        link.close()
        server.stop()
    assert planned.stop_reason == "needs approval"
    assert planned.steps[-1].verdict == "confirm"
    assert planned.steps[-1].status == "waiting"
    assert not any(step.command.startswith("done") for step in planned.steps)
    assert any(command.startswith("done") for command, _verdict in planned.remaining)


def test_gemini_planner_uses_mock_http(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    def handler(request: httpx.Request) -> httpx.Response:
        assert "generativelanguage.googleapis.com" in str(request.url)
        return httpx.Response(
            200,
            json={
                "candidates": [
                    {
                        "content": {
                            "parts": [
                                {"text": 'open "Notepad"\ntype "hello"\ndone "typed"\n'}
                            ]
                        }
                    }
                ],
                "usageMetadata": {"promptTokenCount": 3, "candidatesTokenCount": 4},
            },
        )

    guard = EgressGuard(
        "generativelanguage.googleapis.com",
        transport=httpx.MockTransport(handler),
    )
    provider = GeminiProvider(guard=guard, api_key="k", model="gemini-2.5-flash")
    session = Session(provider)
    session.pause.resume()
    commands = session.run("please write a greeting in the editor")
    lines = [line for line, _verdict in commands]
    assert lines[0].startswith("open")
    assert any(line.startswith("done") for line in lines)
    guard.close()


def test_plain_words_for_plan_rows() -> None:
    assert plain_words('click 10 20 "Save"') == "Click Save"
    assert plain_words('type "hello"') == "Type hello"


def test_brain_host_writes_session_files(tmp_path, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    host = BrainHost()
    host.start()
    try:
        assert (tmp_path / "session.token").exists()
        assert (tmp_path / "airborne.pid").exists()
        assert host.alive()
    finally:
        host.stop()
    assert not (tmp_path / "airborne.pid").exists()

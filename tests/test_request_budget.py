"""Accessibility-first planning, element IDs, frame budget, and saved requests."""

from brain.planner.elements import element_list, resolve_element, tree_is_enough
from brain.planner.instant import parse_instant
from brain.privacy.frames import budget_frame
from brain.privacy.types import AccessibleNode, FrameInput, Rect
from brain.providers.mock import MockProvider
from brain.replay.log import TimingLog, replay
from brain.session import Session
from tests.helpers import png_bytes

from airborne_shell.executor import Executor


def _node(name: str, element_id: int, x: int = 10) -> AccessibleNode:
    return AccessibleNode(
        role="Button",
        name=name,
        bounds=Rect(x, 20, 40, 16),
        enabled=True,
        focused=name == "Save",
        element_id=element_id,
    )


def test_element_list_includes_role_name_bounds_and_state() -> None:
    text = element_list([_node("Save", 1)])
    assert "element:1" in text
    assert "role=Button" in text
    assert "name=Save" in text
    assert "bounds=10,20,40,16" in text
    assert "enabled=true" in text
    assert "focused=true" in text


def test_click_element_resolves_locally() -> None:
    resolved = resolve_element("click element:1", [_node("Save", 1, x=10)])
    assert resolved.startswith("click 30 28")
    executor = Executor()
    executor.nodes = [_node("Save", 1)]
    assert executor.run("click element:1", paused=False) == "preview"
    assert executor.actions[-1].startswith("preview:click 30 28")


def test_tree_is_enough_skips_screenshot_and_empty_tree_sends_one() -> None:
    provider = MockProvider(reply='click element:1\ndone "ok"\n')
    frame = FrameInput(
        image_png=png_bytes(width=900, height=500),
        window_title="Notes",
        app_name="notepad",
        nodes=[_node("Save", 1)],
        ocr_spans=[],
    )
    session = Session(provider)
    session.run("activate the save control", frame)
    assert provider.payloads
    assert provider.payloads[0]["images"] == []

    empty = MockProvider(reply='say "looking"\ndone "ok"\n')
    bare = FrameInput(
        image_png=png_bytes(width=900, height=500),
        window_title="Canvas",
        app_name="paint",
        nodes=[],
        ocr_spans=[],
    )
    Session(empty).run("activate the save control", bare)
    assert len(empty.payloads[0]["images"]) == 1


def test_planner_cache_saves_a_repeated_request() -> None:
    provider = MockProvider(reply='say "Keshav is on it"\ndone "ok"\n')
    session = Session(provider)
    session.run("tidy the desktop")
    session.run("tidy the desktop")
    assert len(provider.payloads) == 1
    assert session.saved_requests >= 1


def test_notepad_sentence_uses_no_model_call() -> None:
    provider = MockProvider()
    commands = Session(provider).run("open Notepad and type hello there")
    assert commands[0][0] == 'open "Notepad"'
    assert commands[1][0] == 'type "hello there"'
    assert provider.payloads == []


def test_expanded_instant_grammar() -> None:
    assert parse_instant("new tab") == ["press ctrl+t"]
    assert parse_instant("close tab") == ["press ctrl+w"]
    assert parse_instant("copy") == ["press ctrl+c"]
    assert parse_instant("paste") == ["press ctrl+v"]
    assert parse_instant("undo") == ["press ctrl+z"]
    assert parse_instant("snap left") == ["press win+left"]
    assert parse_instant("search for invoices")[0] == "press ctrl+l"
    assert parse_instant("find Save") == ['find "Save"']
    assert parse_instant("close Notepad") == ['close "Notepad"']
    assert parse_instant("go to https://example.com") == ['open "https://example.com"']


def test_frame_budget_downscales_longest_edge() -> None:
    framed = budget_frame(png_bytes(width=1600, height=900), max_edge_px=768, jpeg_quality=70)
    from io import BytesIO

    from PIL import Image

    image = Image.open(BytesIO(framed))
    assert max(image.size) <= 768
    assert image.format == "JPEG"


def test_replay_shows_saved_request_count(tmp_path) -> None:
    path = tmp_path / "timing.jsonl"
    TimingLog(path).write("plan", observe_ms=1, infer_ms=1, dispatch_ms=1, feedback_ms=1, saved=2)
    table = replay(path)
    assert "saved 2 requests" in table
    assert tree_is_enough([_node("Save", 1)], "click Save")

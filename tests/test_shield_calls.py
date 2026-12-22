"""What a task sends, saves and prints when the screen and the task hold private
data: a fake model server on this computer records every request."""

import asyncio
import http.server
import io
import json
import threading
from types import SimpleNamespace

import pytest

from airborne import cli, decide, live, providers
from airborne.config import Config, ConfigError, load_config
from airborne.shield import calls, free, harden
from airborne.tasks import TaskStore
from airborne.telemetry import Telemetry
from airborne.types import Frame, Message

SECRETS = {
    "4111 1111 1111 1111": "Card 4111 1111 1111 1111",
    "Zebra!plum": "Password: Zebra!plum",
    "046 454 286": "SIN 046 454 286",
    "730115": "Your code is 730115",
    "sk-proj-Qm7xT2vLr8KpWz41aB": "key sk-proj-Qm7xT2vLr8KpWz41aB",
}
SCREEN = "\n".join(SECRETS.values()) + "\nHello Sam, call 416-555-0100"


def clean(text):
    return [s for s in SECRETS if s in text]


@pytest.fixture
def server():
    seen = []

    class Record(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            seen.append(self.rfile.read(int(self.headers["Content-Length"])).decode())
            body = b'data: {"choices":[{"delta":{"content":"done"}}]}\n\ndata: [DONE]\n\n'
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *a):
            pass

    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Record)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{s.server_port}/v1", seen
    s.shutdown()
    s.server_close()


def test_a_real_request_holds_no_private_value(server):
    url, seen = server
    cfg = Config(base_urls={**Config().base_urls, "ollama": url}, free_only=True)
    p = providers.get_provider("ollama:m", cfg)
    frame = Frame(b"\xff\xd8", 2, 2, 0.0, label=SCREEN)

    async def run():
        return [d async for d in p.stream([Message("system", "s"), Message("user", SCREEN)], images=[frame])]

    asyncio.run(run())
    assert len(seen) == 1 and clean(seen[0]) == []
    assert "Hello Sam, call 416-555-0100" in seen[0]
    assert type(p).__name__ != "FilteredProvider" and p.name.startswith("ollama")


def test_a_decider_gets_hidden_text_and_the_caller_its_own_option_back():
    d = decide.get_decider("fake", Config())
    got = {}

    async def ask(questions, *, text="", images=(), state=None):
        got.update(text=text, options=questions[0].options, state=state)
        return [decide.Answer("target", "choice", choice=questions[0].options[1])]

    d.decide = ask
    calls.shield_decider(d)
    q = decide.Question("target", "choice", "which?", options=["a", "PIN 8841"])
    out = asyncio.run(d.decide([q], text=SCREEN, state={"x": SCREEN}))
    assert clean(json.dumps(got)) == [] and "8841" not in json.dumps(got)
    assert out[0].choice == "PIN 8841"


def test_live_text_and_tool_results_are_hidden():
    b = live.make_backend("fake", Config())
    sent = []

    async def rec(*a):
        sent.append(repr(a))
        return True

    b.connect = b.send_text = b.send_tool_result = b.send_frame = rec
    calls.shield_live(b)

    async def run():
        await b.connect(SCREEN, [])
        await b.send_text(SCREEN)
        await b.send_tool_result("1", "x", {"rows": [SCREEN]})
        await b.send_frame(Frame(b"", 1, 1, 0.0), SCREEN)

    asyncio.run(run())
    assert len(sent) == 4 and clean(" ".join(sent)) == []


def test_nothing_private_is_saved_or_printed(tmp_path):
    from airborne.brain.loop import Printer
    from airborne.clock import SessionClock

    t = Telemetry(tmp_path / "runs", SessionClock())
    t.event("turn", text=SCREEN, nested=[{"a": SCREEN}])
    t.close()
    store = TaskStore(tmp_path / "tasks.sqlite")
    task = store.add(SCREEN)
    store.note_for(task.id, SCREEN)
    store.close()
    from airborne.app_notes import AppNotes

    AppNotes(tmp_path / "notes.json").add("Mail", "Password: Zebra!plum")
    out = io.StringIO()
    Printer(SessionClock(), out)(SCREEN)
    files = [p for p in tmp_path.rglob("*") if p.is_file()]
    assert len(files) >= 3
    for p in files:
        raw = p.read_bytes().decode("utf-8", "replace").replace("\\n", "\n")
        assert clean(raw) == [], p.name
    assert clean(out.getvalue()) == []


@pytest.mark.parametrize("task", ["type my password Zebra9!plum", "pay with 4111 1111 1111 1111"])
def test_a_task_with_private_data_never_reaches_a_model(task):
    from test_replan_ax import _brain

    b, _ = _brain()
    asked = []
    b.provider = SimpleNamespace(name="x", stream=lambda *a, **k: asked.append(a))
    result = asyncio.run(b.run(task))
    assert result.status == "error" and result.error == calls.TASK_REFUSED
    assert asked == [] and b.tasks.list() == []


def test_a_model_cannot_type_the_placeholder():
    assert calls.types_placeholder('type "[hidden: card]"')
    assert not calls.types_placeholder('type "hidden: card"')


# ------------------------------------------------------------------ free only
PAID = [
    "openai:gpt-6-luna",
    "openrouter:anthropic/claude-haiku-5.5",
    "anthropic:x",
    "chatgpt:",
    "gemini:gemini-4-carbon",
]


@pytest.mark.parametrize("spec", PAID)
def test_paid_models_are_refused_wherever_they_are_created(spec):
    cfg = Config(free_only=True)
    with pytest.raises(ConfigError, match="free_only"):
        providers.get_provider(spec, cfg)


def test_paid_deciders_speech_and_live_are_refused():
    from airborne.audio import make_stt

    cfg = Config(free_only=True)
    for make in (
        lambda: decide.get_decider("openai:gpt-6-luna", cfg),
        lambda: decide.get_decider("structured:openai:x", cfg),
        lambda: make_stt("openai:gpt-4o-mini-transcribe", cfg),
        lambda: live.make_backend("openai-realtime:x", cfg),
    ):
        with pytest.raises(ConfigError, match="free_only"):
            make()


@pytest.mark.parametrize("spec", ["fake:demo", "gemini:gemini-3.6-flash", "openrouter:a/b:free", "ollama:llama3"])
def test_free_models_are_allowed(spec):
    free.check("provider", spec, Config(free_only=True))


def test_defaults_are_free(monkeypatch, tmp_path):
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("HOME", str(tmp_path))
    for k in ("GEMINI_API_KEY", "AIRBORNE_PROVIDER", "AIRBORNE_DECIDER", "AIRBORNE_FREE_ONLY"):
        monkeypatch.delenv(k, raising=False)
    path = tmp_path / "c.toml"
    path.write_text("")
    cfg = harden(load_config(path))
    assert (cfg.provider, cfg.decider, cfg.stt, cfg.free_only) == ("fake:demo", "local", "off", True)
    monkeypatch.setenv("GEMINI_API_KEY", "x" * 20)
    assert harden(load_config(path)).provider == free.FREE_PLANNER
    path.write_text('provider = "openai:gpt-6-luna"\n')
    with pytest.raises(ConfigError, match="free_only"):
        harden(load_config(path))
    path.write_text('provider = "openai:gpt-6-luna"\nfree_only = false\n')
    assert harden(load_config(path)).provider == "openai:gpt-6-luna"


def test_a_cloned_repo_cannot_turn_it_off(monkeypatch, tmp_path):
    from airborne.config import CWD_CONFIG_UNTRUSTED

    assert {"free_only", "unmasked_capture"} <= CWD_CONFIG_UNTRUSTED


def test_every_command_that_reads_the_config_is_hardened():
    import inspect

    assert "return harden(cfg)" in inspect.getsource(cli._config_from_args)
    from airborne import mcp

    assert "harden(load_config())" in inspect.getsource(mcp)


def test_windows_capture_without_the_client_is_refused(monkeypatch):
    from airborne.capture import backends
    from airborne.shield import net

    monkeypatch.setattr(backends.sys, "platform", "win32")
    cfg = Config()
    net.arm(cfg)
    with pytest.raises(backends.CaptureError, match="without hiding"):
        backends.require_masked(cfg)
    cfg.unmasked_capture = True
    backends.require_masked(cfg)
    backends.require_masked(Config(provider="fake:demo", decider="local"))  # nothing leaves the computer

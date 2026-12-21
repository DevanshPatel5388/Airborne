"""Local MCP server. Localhost only, token required, same privacy gate."""

from __future__ import annotations

import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any

from brain.pause import PauseSwitch
from brain.privacy.blocklist import load_blocklist, matches_blocklist
from brain.privacy.pipeline import filter_payload
from brain.privacy.types import FrameInput
from brain.safety.resolve_then_classify import resolve_then_classify
from brain.session import Session

TOOLS = (
    "airborne_screenshot",
    "airborne_do",
    "airborne_status",
    "airborne_pause",
    "airborne_stop",
)

TOOL_SCHEMAS = [
    {
        "name": "airborne_screenshot",
        "description": "Return a privacy-filtered screenshot summary.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "airborne_do",
        "description": "Run a request through the safety gate.",
        "inputSchema": {
            "type": "object",
            "properties": {"text": {"type": "string"}},
            "required": ["text"],
        },
    },
    {
        "name": "airborne_status",
        "description": "Return pause, stop, and budget state.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "airborne_pause",
        "description": "Pause capture and actions.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "airborne_stop",
        "description": "Stop the current task.",
        "inputSchema": {"type": "object", "properties": {}},
    },
]


class McpState:
    """Shared MCP runtime state."""

    def __init__(self, token: str, session: Session, pause: PauseSwitch) -> None:
        self.token = token
        self.session = session
        self.pause = pause
        self.last_frame: FrameInput | None = None
        self.stopped = False


def handle_tool(state: McpState, name: str, arguments: dict[str, Any]) -> dict[str, Any]:
    """Run one MCP tool through the privacy filter and safety gate."""

    if name not in TOOLS:
        return {"error": f"unknown tool {name}"}
    if name == "airborne_status":
        return {
            "paused": state.pause.paused(),
            "stopped": state.stopped,
            "budget": state.session.budget.snapshot(),
        }
    if name == "airborne_pause":
        state.pause.pause()
        return {"paused": True}
    if name == "airborne_stop":
        state.stopped = True
        state.pause.pause()
        return {"stopped": True}
    if name == "airborne_screenshot":
        if state.pause.paused() or state.last_frame is None:
            return {"protected": True, "image": None}
        result = filter_payload(state.last_frame, run_ocr=True)
        return {"protected": result.protected, "bytes": len(result.image_png)}
    if name == "airborne_do":
        if state.pause.paused() or state.stopped:
            return {"commands": []}
        text = str(arguments.get("text") or "")
        screen_text = ""
        protected = False
        if state.last_frame is not None:
            filtered = filter_payload(state.last_frame, run_ocr=True)
            screen_text = filtered.accessibility
            protected = filtered.protected or matches_blocklist(
                load_blocklist(),
                window_title=state.last_frame.window_title,
                app_name=state.last_frame.app_name,
                url=state.last_frame.url,
            )
        nodes = state.last_frame.nodes if state.last_frame is not None else []
        resolved = resolve_then_classify(
            text,
            nodes,
            screen_text=screen_text,
            protected=protected,
            gate=state.session.gate,
            window_title=state.last_frame.window_title if state.last_frame else "",
            image_png=state.last_frame.image_png if state.last_frame else None,
        )
        decision = resolved.decision
        if decision.verdict == "block":
            return {
                "commands": [],
                "blocked": decision.reason,
                "category": decision.category,
                "injection_suspected": decision.injection_suspected,
            }
        commands = state.session.run(text, state.last_frame)
        return {
            "commands": commands,
            "category": decision.category,
            "injection_suspected": decision.injection_suspected,
        }
    return {"error": "unhandled"}


def handle_rpc(state: McpState, request: dict[str, Any]) -> dict[str, Any]:
    """Handle one MCP JSON-RPC request."""

    req_id = request.get("id")
    method = str(request.get("method") or "")
    params = dict(request.get("params") or {})
    if method == "initialize":
        result: dict[str, Any] = {
            "protocolVersion": "2024-11-05",
            "serverInfo": {"name": "airborne", "version": "0.1.0"},
            "capabilities": {"tools": {}},
        }
    elif method == "tools/list":
        result = {"tools": TOOL_SCHEMAS}
    elif method == "tools/call":
        name = str(params.get("name") or "")
        arguments = dict(params.get("arguments") or {})
        payload = handle_tool(state, name, arguments)
        result = {"content": [{"type": "text", "text": json.dumps(payload)}]}
    elif method == "notifications/initialized":
        return {}
    else:
        return {
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {"code": -32601, "message": f"unknown method {method}"},
        }
    return {"jsonrpc": "2.0", "id": req_id, "result": result}


def serve_mcp(host: str, port: int, state: McpState) -> ThreadingHTTPServer:
    """Bind the MCP HTTP server to loopback only."""

    if host not in {"127.0.0.1", "localhost", "::1"}:
        raise ValueError("MCP binds to localhost only")

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self) -> None:  # noqa: N802
            auth = self.headers.get("Authorization", "")
            if auth != f"Bearer {state.token}":
                payload = b"unauthorized"
                self.send_response(401)
                self.send_header("Content-Type", "text/plain")
                self.send_header("Content-Length", str(len(payload)))
                self.send_header("Connection", "close")
                self.end_headers()
                self.wfile.write(payload)
                self.wfile.flush()
                return
            length = int(self.headers.get("Content-Length") or 0)
            body = json.loads(self.rfile.read(length) or b"{}")
            if "method" in body:
                result = handle_rpc(state, body)
            else:
                tool = str(body.get("tool") or "")
                arguments = dict(body.get("arguments") or {})
                result = handle_tool(state, tool, arguments)
            payload = json.dumps(result).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)

        def log_message(self, format: str, *args: object) -> None:  # noqa: A003
            return

    return ThreadingHTTPServer((host, port), Handler)


def run_stdio(state: McpState) -> None:
    """Serve MCP JSON-RPC on stdin/stdout. Requires the local MCP token."""

    import os

    expected = os.environ.get("AIRBORNE_MCP_TOKEN") or state.token
    authed = False
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        request = json.loads(line)
        params = dict(request.get("params") or {})
        if not authed:
            token = str(params.get("token") or os.environ.get("AIRBORNE_MCP_TOKEN") or "")
            if token != expected and request.get("method") != "initialize":
                sys.stdout.write(
                    json.dumps(
                        {
                            "jsonrpc": "2.0",
                            "id": request.get("id"),
                            "error": {"code": -32000, "message": "auth required"},
                        }
                    )
                    + "\n"
                )
                sys.stdout.flush()
                continue
            if request.get("method") == "initialize":
                token = str(params.get("token") or token)
                if token != expected:
                    sys.stdout.write(
                        json.dumps(
                            {
                                "jsonrpc": "2.0",
                                "id": request.get("id"),
                                "error": {"code": -32000, "message": "auth required"},
                            }
                        )
                        + "\n"
                    )
                    sys.stdout.flush()
                    continue
                authed = True
        response = handle_rpc(state, request)
        if response:
            sys.stdout.write(json.dumps(response) + "\n")
            sys.stdout.flush()

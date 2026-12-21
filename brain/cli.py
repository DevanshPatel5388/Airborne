"""Airborne command line."""

from __future__ import annotations

import argparse
import os
import stat
import sys
from pathlib import Path

from brain import __version__
from brain.audit import AuditLog
from brain.pause import PauseSwitch
from brain.replay.log import replay
from brain.runtime import load_runtime_config
from brain.wizard import run_wizard

PAUSE = PauseSwitch()


def main(argv: list[str] | None = None) -> int:
    """Run the Airborne CLI."""

    parser = argparse.ArgumentParser(prog="airborne", description="Airborne voice and screen agent")
    parser.add_argument("--version", action="store_true", help="Print the package version")
    sub = parser.add_subparsers(dest="command")
    sub.add_parser("doctor", help="Show config and the current network allowlist")
    models = sub.add_parser("models", help="List free models for enabled providers")
    models.add_argument("--refresh", action="store_true", help="Read current free model lists")
    setup = sub.add_parser("setup", help="First-run provider wizard")
    setup.add_argument("--provider")
    setup.add_argument("--planner-model")
    setup.add_argument("--decision-model")
    setup.add_argument("--base-url", default="")
    sub.add_parser("pause", help="Pause capture and actions")
    sub.add_parser("resume", help="Resume after pause")
    sub.add_parser("replay", help="Print timing logs")
    sub.add_parser("sent", help="Print the What was sent audit log")
    sub.add_parser("serve", help="Start the local brain server")
    skills = sub.add_parser("skills", help="List, show, or delete local skills")
    skills.add_argument("action", choices=["list", "show", "delete"])
    skills.add_argument("name", nargs="?")
    mcp = sub.add_parser("mcp", help="Start the local MCP server")
    mcp.add_argument("--stdio", action="store_true", help="Speak MCP JSON-RPC on stdin/stdout")
    args = parser.parse_args(argv)

    if args.version:
        print(__version__)
        return 0
    if args.command == "doctor":
        return _doctor()
    if args.command == "models":
        return _models(refresh=bool(args.refresh))
    if args.command == "skills":
        return _skills(args.action, args.name)
    if args.command == "setup":
        interactive = not (args.provider and args.planner_model and args.decision_model)
        path = run_wizard(
            provider=args.provider,
            planner_model=args.planner_model,
            decision_model=args.decision_model,
            base_url=args.base_url,
            interactive=interactive,
        )
        print(f"Saved provider settings to {path}")
        print("API key stored in the OS keychain.")
        return 0
    if args.command == "pause":
        PAUSE.pause()
        print("Paused: Airborne can't see you")
        return 0
    if args.command == "resume":
        PAUSE.resume()
        print("Keshav is ready")
        return 0
    if args.command == "replay":
        print(replay())
        return 0
    if args.command == "sent":
        rows = AuditLog().read()
        print(f"{len(rows)} payloads")
        for row in rows:
            print(row.get("kind"), row.get("payload"))
        return 0
    if args.command == "serve":
        import time

        from brain.paths import data_dir
        from brain.serve import start_brain

        server, token, port = start_brain()
        _write_secret(data_dir() / "session.token", token)
        _write_secret(data_dir() / "session.port", str(port))
        print(f"Brain listening on 127.0.0.1:{port}")
        print("Session token written to the local data folder; it is not logged.")
        try:
            while True:
                time.sleep(0.5)
        except KeyboardInterrupt:
            server.stop()
        return 0
    if args.command == "mcp":
        import secrets

        from brain.mcp.server import McpState, run_stdio, serve_mcp
        from brain.paths import data_dir
        from brain.runtime import build_session

        token = secrets.token_hex(16)
        pause = PauseSwitch()
        state = McpState(token, build_session(pause=pause), pause)
        _write_secret(data_dir() / "mcp.token", token)
        if args.stdio:
            os.environ["AIRBORNE_MCP_TOKEN"] = token
            run_stdio(state)
            return 0
        server = serve_mcp("127.0.0.1", 8766, state)
        print("MCP listening on 127.0.0.1:8766")
        print("MCP token written to the local data folder; it is not logged.")
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            server.shutdown()
        return 0

    parser.print_help()
    return 0


def _write_secret(path: Path, value: str) -> None:
    path.write_text(value, encoding="utf-8")
    path.chmod(stat.S_IRUSR | stat.S_IWUSR)


def _doctor() -> int:
    """Print provider selection and allowed hosts. Does not contact the network."""

    from brain.net.egress import guard_from_config

    config = load_runtime_config()
    try:
        guard = guard_from_config(config)
    except ValueError as exc:
        print(f"config error: {exc}", file=sys.stderr)
        return 1

    from brain.keystore import default_keystore
    from brain.privacy.ocr import TESSERACT_MISSING, tesseract_info

    provider = config.provider.name or "demo"
    print(f"Airborne {__version__}")
    print(f"companion: {config.companion_name}")
    print(f"provider: {provider}")
    if provider in {"", "demo"}:
        print("Demo planner active. Run airborne setup to use your own AI.")
    print(f"planner model: {config.provider.planner_model or '(unset)'}")
    print(f"decision model: {config.provider.decision_model or '(unset)'}")
    print(f"paused: {PAUSE.paused()}")
    info = tesseract_info()
    if info is None:
        print(TESSERACT_MISSING)
    else:
        print(f"Tesseract found: {info[0]} ({info[1]})")
    key_present = bool(default_keystore().get())
    print(f"API key in keychain: {'yes' if key_present else 'no'}")
    print(f"pause hotkey: {config.pause_hotkey}")
    registered = _hotkey_registered()
    print(f"hotkey listener registered: {'yes' if registered else 'no'}")
    print(f"redact contact info: {'on' if config.redact_contact_info else 'off'}")
    from brain.providers.quota import QuotaBook

    book = QuotaBook(limits=config.quota_limits)
    print("free quota:")
    for name in config.free_providers or ("gemini", "groq", "openrouter", "cloudflare"):
        snap = book.remaining(name)
        print(f"  {name}: {snap.minute_left}/min, {snap.day_left}/day")
    print("allowed hosts:")
    for host in sorted(guard.allowed_hosts()):
        print(f"  {host}")
    print("API keys are read from the OS keychain, never from files.")
    guard.close()
    return 0


def _skills(action: str, name: str | None) -> int:
    """List, show, or delete a local skill. Replay never calls a model."""

    from brain.skills import delete_skill, list_skills, load_skill

    if action == "list":
        for item in list_skills():
            print(item)
        return 0
    if not name:
        print("skill name required")
        return 1
    if action == "show":
        skill = load_skill(name)
        print(skill["name"])
        for step in skill["steps"]:
            print(step)
        return 0
    delete_skill(name)
    print(f"deleted {name}")
    return 0


def _models(*, refresh: bool) -> int:
    """Print free models. Refresh reads provider catalogs and writes a local cache."""

    from brain.keystore import default_keystore
    from brain.net.egress import guard_from_config
    from brain.providers.free_guard import FREE_MODELS
    from brain.providers.models import cached_free_models, refresh_free_models

    config = load_runtime_config()
    if not refresh:
        cached = cached_free_models()
        source = cached or {name: sorted(ids) for name, ids in FREE_MODELS.items()}
        for name, models in source.items():
            print(name)
            for model in models:
                print(f"  {model}")
        return 0
    store = default_keystore()
    keys = {name: key for name in config.free_providers if (key := store.get_named(name))}
    guard = guard_from_config(config)
    try:
        found = refresh_free_models(
            guard,
            keys=keys,
            account_id=config.cloudflare_account_id,
        )
    finally:
        guard.close()
    for name, models in found.items():
        print(name)
        for model in models:
            print(f"  {model}")
    return 0


def _hotkey_registered() -> bool:
    try:
        from airborne_shell.hotkeys import hotkey_listener_registered

        return hotkey_listener_registered()
    except Exception:
        return False


if __name__ == "__main__":
    raise SystemExit(main())

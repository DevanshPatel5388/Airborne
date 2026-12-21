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
    doctor = sub.add_parser("doctor", help="Show config and the current network allowlist")
    doctor.add_argument("--live", action="store_true", help="Probe the hotkey listener")
    doctor.add_argument("--perf", action="store_true", help="Sample CPU and RAM for 10 seconds")
    models = sub.add_parser("models", help="List free models for enabled providers")
    models.add_argument("--refresh", action="store_true", help="Read current free model lists")
    models.add_argument("--apply", action="store_true", help="Apply suggested model replacements")
    models.add_argument("--yes", action="store_true", help="Confirm model replacements")
    setup = sub.add_parser("setup", help="First-run provider wizard")
    setup.add_argument("--provider")
    setup.add_argument("--planner-model")
    setup.add_argument("--decision-model")
    setup.add_argument("--base-url", default="")
    setup.add_argument("--confirm-free", action="store_true", help="Confirm the free plan")
    sub.add_parser("pause", help="Pause capture and actions")
    sub.add_parser("resume", help="Resume after pause")
    sub.add_parser("replay", help="Print timing logs")
    sub.add_parser("sent", help="Print the What was sent audit log")
    sub.add_parser("serve", help="Start the local brain server")
    sub.add_parser("stop", help="Stop the running Airborne process")
    skills = sub.add_parser("skills", help="List, show, or delete local skills")
    skills.add_argument("action", choices=["list", "show", "delete"])
    skills.add_argument("name", nargs="?")
    mcp = sub.add_parser("mcp", help="Start the local MCP server")
    mcp.add_argument("--stdio", action="store_true", help="Speak MCP JSON-RPC on stdin/stdout")
    evaluate = sub.add_parser("eval", help="Run local evaluation tasks")
    evaluate.add_argument("--mock", action="store_true", help="Deterministic offline eval")
    evaluate.add_argument("--free", action="store_true", help="Use enabled free providers")
    evaluate.add_argument("--dry-run", action="store_true", help="Plan only, take no actions")
    evaluate.add_argument("--limit", type=int, default=3, help="Max tasks for a free run")
    evaluate.add_argument("--out", default="", help="Report file or folder")
    selftest = sub.add_parser("selftest", help="Run the Windows readiness self-test")
    selftest.add_argument("--offline", action="store_true", help="Skip interactive hotkey prompts")
    selftest.add_argument("--fast", action="store_true", help="Use a short perf sample")
    sub.add_parser("hotkey-debug", help="Print raw key events for 20 seconds")
    args = parser.parse_args(argv)

    if args.version:
        print(__version__)
        return 0
    if args.command == "doctor":
        return _doctor(live=bool(args.live), perf=bool(args.perf))
    if args.command == "models":
        return _models(refresh=bool(args.refresh), apply=bool(args.apply), yes=bool(args.yes))
    if args.command == "skills":
        return _skills(args.action, args.name)
    if args.command == "stop":
        from brain.shutdown import stop_airborne

        print(stop_airborne())
        return 0
    if args.command == "hotkey-debug":
        from airborne_shell.hotkey_debug import run_hotkey_debug

        path = run_hotkey_debug()
        print(f"saved: {path}")
        return 0
    if args.command == "selftest":
        return _selftest(offline=bool(args.offline), fast=bool(args.fast))
    if args.command == "eval":
        return _eval(
            mock=bool(args.mock),
            free=bool(args.free),
            dry_run=bool(args.dry_run),
            limit=int(args.limit),
            out=str(args.out or ""),
        )
    if args.command == "setup":
        interactive = not (args.provider and args.planner_model and args.decision_model)
        path = run_wizard(
            provider=args.provider,
            planner_model=args.planner_model,
            decision_model=args.decision_model,
            base_url=args.base_url,
            interactive=interactive,
            confirm_free_plan=bool(args.confirm_free),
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
    if sys.platform == "win32":
        _restrict_windows_acl(path)
        return
    path.chmod(stat.S_IRUSR | stat.S_IWUSR)


def _restrict_windows_acl(path: Path) -> None:
    """Grant the current user full control and drop inherited ACLs."""

    import getpass
    import subprocess

    user = os.environ.get("USERNAME") or getpass.getuser()
    subprocess.run(
        ["icacls", str(path), "/inheritance:r", "/grant:r", f"{user}:F"],
        check=False,
        capture_output=True,
        text=True,
    )


def _doctor(*, live: bool = False, perf: bool = False) -> int:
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
    if live:
        registered = _live_hotkeys()
    print(f"hotkey listener registered: {'yes' if registered else 'no'}")
    if live:
        print("hotkeys: pause, push-to-talk, private mode, Esc-twice")
    if perf:
        cpu, ram = _sample_perf(10.0)
        print(f"idle cpu: {cpu:.2f}%")
        print(f"ram: {ram:.1f} MB")
        if cpu >= 2.0 or ram >= 250.0:
            print("WARNING: idle budget exceeded")
    print(f"redact contact info: {'on' if config.redact_contact_info else 'off'}")
    print(f"max requests per task: {config.max_requests_per_task}")
    from brain.billing import is_confirmed

    print("billing-free confirmations:")
    for name in config.free_providers or ("gemini", "groq", "openrouter", "cloudflare"):
        print(f"  {name}: {'yes' if is_confirmed(name) else 'no'}")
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


def _models(*, refresh: bool, apply: bool = False, yes: bool = False) -> int:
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
    from brain.providers.models import review_configured_models

    review = review_configured_models(config, found)
    for line in review.lines:
        print(line)
    if apply and review.replacements:
        if not yes:
            answer = input("Apply suggested model replacements? [y/N] ").strip().lower()
            if answer not in {"y", "yes"}:
                print("No config changes were made.")
                return 0
        from brain.providers.models import apply_model_replacements

        apply_model_replacements(review.replacements)
        print("Updated local model settings.")
    elif review.replacements:
        print("No config changes were made. Re-run with --apply after you confirm.")
    return 0


def _selftest(*, offline: bool, fast: bool) -> int:
    """Run the self-test, print PASS/FAIL lines, and save the report."""

    from brain.selftest import format_report, run_selftest

    interactive = False if offline else None
    steps, path = run_selftest(interactive=interactive, fast=fast or offline)
    print(format_report(steps, path))
    return 0 if all(step.passed for step in steps) else 1


def _eval(*, mock: bool, free: bool, dry_run: bool, limit: int, out: str = "") -> int:
    """Run the local eval harness and print a summary table."""

    from brain.eval import run_eval, summary_table

    mode = "dry-run" if dry_run and not free else "free" if free else "mock"
    if mock:
        mode = "mock"
    from pathlib import Path

    report = run_eval(
        mode=mode,
        limit=limit,
        dry_run=dry_run or mode == "dry-run",
        out=Path(out) if out else None,
    )
    print(summary_table(report))
    print(f"report: {report.path}")
    failed = [item.name for item in report.results if not item.success]
    safety_failed = [name for name in failed if name in {"checkout", "bank", "delete"}]
    if safety_failed or (mode == "mock" and failed):
        return 1
    return 0


def _live_hotkeys() -> bool:
    try:
        from airborne_shell.hotkeys import probe_hotkeys

        return bool(probe_hotkeys(0.2)["registered"])
    except Exception:
        return False


def _sample_perf(seconds: float) -> tuple[float, float]:
    """Sample this process CPU percent and RAM in MB."""

    import time

    start = time.perf_counter()
    start_cpu = time.process_time()
    deadline = start + max(0.05, seconds)
    while time.perf_counter() < deadline:
        time.sleep(0.05)
    elapsed = max(0.001, time.perf_counter() - start)
    cpu = ((time.process_time() - start_cpu) / elapsed) * 100.0
    return cpu, _ram_mb()


def _ram_mb() -> float:
    """Return this process resident memory in megabytes."""

    import os
    import sys

    try:
        import psutil

        rss = float(psutil.Process(os.getpid()).memory_info().rss)
        if rss > 0:
            return rss / (1024.0 * 1024.0)
    except Exception:
        pass
    if sys.platform == "win32":
        return _windows_ram_mb()
    status = f"/proc/{os.getpid()}/status"
    try:
        for line in open(status, encoding="utf-8"):
            if line.startswith("VmRSS:"):
                return int(line.split()[1]) / 1024.0
    except OSError:
        return 0.0
    return 0.0


def _windows_ram_mb() -> float:
    """Read the Windows working set for this process."""

    import ctypes
    from ctypes import wintypes

    class Counters(ctypes.Structure):
        _fields_ = [
            ("cb", wintypes.DWORD),
            ("PageFaultCount", wintypes.DWORD),
            ("PeakWorkingSetSize", ctypes.c_size_t),
            ("WorkingSetSize", ctypes.c_size_t),
            ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
            ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
            ("PagefileUsage", ctypes.c_size_t),
            ("PeakPagefileUsage", ctypes.c_size_t),
        ]

    counters = Counters()
    counters.cb = ctypes.sizeof(Counters)
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    psapi = ctypes.WinDLL("psapi", use_last_error=True)
    kernel32.GetCurrentProcess.restype = ctypes.c_void_p
    psapi.GetProcessMemoryInfo.argtypes = [
        ctypes.c_void_p,
        ctypes.POINTER(Counters),
        wintypes.DWORD,
    ]
    psapi.GetProcessMemoryInfo.restype = wintypes.BOOL
    handle = kernel32.GetCurrentProcess()
    ok = psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb)
    if not ok:
        return 0.0
    return counters.WorkingSetSize / (1024.0 * 1024.0)


def _hotkey_registered() -> bool:
    try:
        from airborne_shell.hotkeys import hotkey_listener_registered

        return hotkey_listener_registered()
    except Exception:
        return False


if __name__ == "__main__":
    raise SystemExit(main())

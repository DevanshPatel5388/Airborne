"""Airborne command line. Milestone 1 exposes version and egress policy."""

from __future__ import annotations

import argparse
import sys

from brain import __version__
from brain.config import load_config
from brain.net.egress import guard_from_config


def main(argv: list[str] | None = None) -> int:
    """Run the Airborne CLI.

    Args:
        argv: Optional argument list. Defaults to sys.argv[1:].

    Returns:
        Process exit code.
    """

    parser = argparse.ArgumentParser(prog="airborne", description="Airborne voice and screen agent")
    parser.add_argument("--version", action="store_true", help="Print the package version")
    sub = parser.add_subparsers(dest="command")
    sub.add_parser("doctor", help="Show config and the current network allowlist")
    args = parser.parse_args(argv)

    if args.version:
        print(__version__)
        return 0

    if args.command == "doctor":
        return _doctor()

    parser.print_help()
    return 0


def _doctor() -> int:
    """Print provider selection and allowed hosts. Does not contact the network."""

    config = load_config()
    try:
        guard = guard_from_config(config)
    except ValueError as exc:
        print(f"config error: {exc}", file=sys.stderr)
        return 1

    provider = config.provider.name or "(none selected)"
    print(f"Airborne {__version__}")
    print(f"companion: {config.companion_name}")
    print(f"provider: {provider}")
    print(f"planner model: {config.provider.planner_model or '(unset)'}")
    print(f"decision model: {config.provider.decision_model or '(unset)'}")
    print("allowed hosts:")
    for host in sorted(guard.allowed_hosts()):
        print(f"  {host}")
    print("API keys are read from the OS keychain in a later milestone, never from files.")
    guard.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

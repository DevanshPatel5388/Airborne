"""The real brain with the scripted fake model, for client tests.

Listens on a free loopback port, prints `PORT <n>`, and serves until stdin
closes. No model, no key, no network beyond 127.0.0.1; the task store is in
memory and nothing is written outside --data-dir.

    python clients/scripts/fake_brain.py --data-dir .scratch/fake-brain
"""

import argparse
import asyncio
import sys

from websockets.asyncio.server import serve

from airborne.config import Config
from airborne.server import Hub, _start_windows_control, take_owner_token


async def main(args) -> None:
    cfg = Config(provider=args.provider, decider="fake", stt="fake:search", data_dir=args.data_dir)
    cfg.live_provider = "fake:fixture"
    # AIRBORNE_OWNER_TOKEN, as `serve` reads it: tests of the owner proof set it.
    hub = Hub(cfg, owner_token=take_owner_token())
    async with serve(hub.websocket, "127.0.0.1", 0, max_size=8 << 20, origins=[None]) as server:
        if args.control:  # the door for MCP clients, as `serve` opens it on Windows
            await _start_windows_control(hub, args.control)
        port = server.sockets[0].getsockname()[1]
        print(f"PORT {port}", flush=True)
        await asyncio.get_running_loop().run_in_executor(None, sys.stdin.read)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--provider", default="fake:demo")
    ap.add_argument("--data-dir", required=True)
    ap.add_argument("--control", help="write the control endpoint to this file")
    asyncio.run(main(ap.parse_args()))

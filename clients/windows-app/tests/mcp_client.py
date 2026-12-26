"""An MCP client, as another agent is one: starts `airborne mcp` from the
settings entry the app shows, gives the open app a task and follows it.

    python mcp_client.py ENTRY.json "open notepad"
"""

import asyncio
import json
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import get_default_environment, stdio_client


async def main(entry, text):
    server = StdioServerParameters(
        command=entry["command"], args=entry["args"], env=get_default_environment() | entry["env"]
    )
    async with stdio_client(server) as (read, write), ClientSession(read, write) as s:
        await s.initialize()
        print("tools:", ", ".join(t.name for t in (await s.list_tools()).tools))

        async def call(name, **args):
            r = await s.call_tool(name, args)
            return r.isError, r.content[0].text if r.content else ""

        print("observe:", *await call("airborne_observe"))
        failed, said = await call("airborne_run_task", text=text)
        print("run_task:", failed, said)
        if failed:
            return 1
        key = json.loads(said)["task_id"]
        for _ in range(120):
            failed, said = await call("airborne_task_status", id=key)
            if failed or json.loads(said)["outcome"]:
                break
            await asyncio.sleep(0.5)
        print("status:", failed, said)
        return 0 if not failed and json.loads(said)["outcome"] == "completed" else 1


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8-sig") as f:
        sys.exit(asyncio.run(main(json.load(f)["mcpServers"]["airborne"], sys.argv[2])))

# Use Airborne from another agent or system (MCP)

Airborne has a local [MCP](https://modelcontextprotocol.io) server. Your agent
gives it a task in plain words, Airborne does it on the screen, and your agent
reads the result. This page is for whoever builds the other side.

## Connect to the Windows app

1. Install and open Airborne, and finish its setup.
2. In **Settings > Agents**, turn on **Let other agents give Airborne tasks**.
   It is off until you do.
3. Press **Copy** there and paste the entry into your client's MCP settings
   (Claude Code, Cursor, Codex or your own). It looks like this:

```json
{
  "mcpServers": {
    "airborne": {
      "command": "C:\\Program Files\\Airborne\\brain\\python\\python.exe",
      "args": ["-I", "-B", "-m", "airborne.cli", "mcp"],
      "env": { "AIRBORNE_MCP_APP_ONLY": "1" }
    }
  }
}
```

The transport is stdio. Keep Airborne open: the server passes requests on to
the running app. From a source checkout, use the checkout's
`.venv\Scripts\python.exe` as the command.

## Tools

| Tool | With the Windows app |
|---|---|
| `airborne_run_task(text, mode?)` | Starts a task; answers `{task_id, title, state}`. `mode` may only be `"dry-run"` (plan, touch nothing) |
| `airborne_task_status(id)` | `state`, `notes` and `outcome` |
| `airborne_tasks()` | The tasks since Airborne was opened (the last 50) |
| `airborne_stop()` | Stops what is running |
| `airborne_observe`, `airborne_act`, `airborne_decide`, `airborne_point`, `airborne_set_mode` | Refused, see below |

`outcome` is `null` while the task runs, then `completed`, `needs_input` (it
ended on a question: bring it to the user and start a new task with the
answer) or `stopped`. Poll about once a second.

```python
task = await session.call_tool("airborne_run_task", {"text": "open notepad and write a shopping list"})
```

Errors come back as tool errors in plain words, for example that Airborne is
paused, busy, or not open. One task runs at a time.

## What the user keeps

- The user picks the mode, the model and what is shared, in the app. A task
  from another agent runs under those choices and cannot change them.
- Another agent never gets a picture of the screen and cannot send clicks or
  keys. It gets what the task reports: its notes and its outcome. Those can
  hold text the model read on the screen, so treat them as private.
- Sending, deleting, paying and account changes still ask the user, in the app.
- Bank and password apps stay closed to it, and Esc twice stops everything.

Do not put passwords or keys in a task.

## Where to change things

| To | Look at |
|---|---|
| Change what a tool does, or add one | `src/airborne/mcp/__init__.py` (tools), `src/airborne/server/agents.py` (what the app allows) |
| Change how the app takes a request | `App::agent` in `clients/windows-app/src/model.rs`, `Cmd::Run` in `worker.rs` |
| Change the messages between brain and app | `protocol/airborne-protocol.v1.json` (`agent.request`, `agent.reply`) |

Airborne is an MCP server only: it does not call other MCP servers itself.
Tests: `tests/test_agents_door.py`, `clients/windows-app/tests/worker.rs`, and
`clients/windows-app/tests/mcp_client.py`, a small client that also works as
an example:

```
python clients/windows-app/tests/mcp_client.py entry.json "open notepad"
```

Work on a branch, and open a pull request to `main`. `make test` runs the
Python tests; the `windows-app` workflow builds the installer and uses the
installed app on a real Windows desktop.

## Without the Windows app

`airborne mcp` with the macOS app, over HTTP, or in dry-run without any app:
see [the README](../README.md#use-it-from-other-agents-mcp).

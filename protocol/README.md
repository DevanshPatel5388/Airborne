# Airborne protocol (version 1)

Brain and shell talk over a local-only WebSocket bound to `127.0.0.1` on a
random high port. Every session starts with a shared auth token that never
leaves the machine.

Messages are JSON objects with this envelope:

```json
{
  "v": 1,
  "type": "hello",
  "id": "7c9e6679-7425-40de-944b-e07fc1f90ae7",
  "ts": 1766330000.123,
  "payload": {}
}
```

| Field | Meaning |
| --- | --- |
| `v` | Protocol version. Must be `1` for this document. |
| `type` | Message name from the table below. |
| `id` | Unique id for this message. |
| `ts` | Unix timestamp in seconds. |
| `payload` | Type-specific object. See `schema.json`. |

## Transport rules

- Bind address is loopback only (`127.0.0.1` or `::1`).
- The shell rejects a connection that does not present the session token.
- Pause, resume, and Esc-twice stop live in the shell process so they still
  work if the brain hangs.
- While paused, the shell sends no frames and no audio.

## Message types

| Type | Direction | Purpose |
| --- | --- | --- |
| `hello` | shell → brain | Authenticate and announce role, OS, and protocol version. |
| `hello_ok` | brain → shell | Accept the session. |
| `hello_deny` | brain → shell | Reject the session. |
| `pause` | either | Enter PAUSED. Capture and mic stop in the shell. |
| `resume` | either | Leave PAUSED. |
| `stop` | either | Cancel the current task and release held keys. |
| `frame` | shell → brain | One changed, downscaled JPEG frame after local privacy filtering. |
| `audio` | shell → brain | Push-to-talk audio chunk. Omitted while paused. |
| `transcript` | brain → shell | Speech-to-text result. |
| `user_text` | shell → brain | Typed request from the tray or overlay. |
| `command` | brain → shell | One executor line (`click`, `type`, `press`, `scroll`, `open`, `say`, `done`). |
| `command_result` | shell → brain | Outcome of one command. |
| `state` | brain → shell | Companion state: `idle`, `listening`, `thinking`, `working`, `paused`, `error`, `done`. |
| `confirm` | brain → shell | Ask before send, delete, pay, post, or credential-adjacent actions. |
| `confirm_reply` | shell → brain | User answer to a confirm prompt. |
| `budget` | brain → shell | Live token and cost counters, or a per-task budget stop. |
| `error` | either | Recoverable or fatal error text with secrets already scrubbed. |

## Command lines

The planner writes one command per line. The shell executes a line only after
the safety gate classifies it. Instant commands skip the planner and still
pass the same gate.

Coordinates are screenshot pixels. The executor maps them to screen points.

## Versioning

`protocol/VERSION` holds the integer version. A peer that sees a different
`v` must send `hello_deny` and close the socket.

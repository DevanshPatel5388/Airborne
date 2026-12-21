# Security

## Network policy

All outbound HTTP in the brain must go through `brain/net/egress.py`. Tests
fail if another module imports an HTTP client, and a second test fails if
source files contain hard-coded external URLs outside the provider host table.

The allowlist is:

1. Loopback: `127.0.0.1`, `::1`, `localhost`
2. The host of the **one** provider selected in `config.toml`

Anything else is denied and written to the local egress log (host and path
only).

## Secrets

- Do not put API keys in `config.toml`, `.env` files that get committed, logs,
  or screenshots.
- `scripts/secret_scan.py` runs in tests and as a local pre-commit hook.
- `.gitignore` excludes local data, logs, and secret-bearing config.

## Later controls

Pause (`Ctrl+Alt+P`), Esc-twice stop, password-field blanking, the safety
gate, and the local MCP token are specified for later milestones. Pause and
Esc-twice will live in the shell process so they still work if the brain hangs.

## Reporting

Report a vulnerability privately to the repository owner. Do not file a public
issue that includes secrets, tokens, or personal screen contents.

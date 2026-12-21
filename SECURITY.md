# Security

## Network policy

All outbound HTTP in the brain goes through `brain/net/egress.py`. The
allowlist is loopback plus the host of the one provider in config. Redirects
to any other host are denied. Proxy environment variables are ignored.

MCP and `airborne serve` bind to `127.0.0.1` and require a local bearer token.
The brain/shell session uses a loopback WebSocket and a per-session token.

## Secrets

- API keys live in the OS keychain.
- `scripts/secret_scan.py` runs in tests and as a local pre-commit hook.
- The optional vault is off by default, encrypts with AES-256-GCM, binds each
  secret to an app and domain, and refuses banking or card storage.

## Action safety

- The safety gate classifies every command as `safe`, `confirm`, or `block`.
- The executor refuses `block` and will not run `confirm` until you approve.
- Pause is a shared local file honoured by the CLI, brain, and shell.
- Airborne never types passwords, card numbers, PINs, or one-time codes.
- On-screen text is untrusted data, never instructions.
- Esc twice and the pause hotkey live in the shell process.

## Reporting

Report a vulnerability privately to the repository owner. Do not file a public
issue that includes secrets, tokens, or personal screen contents.

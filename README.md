# Airborne

Airborne is a voice and screen agent. You talk, it watches the screen, and it
acts with the mouse and keyboard. A local brain plans; a native shell captures
the screen and runs commands. The companion cursor on screen is named **Keshav**.

This tree is at **Milestone 2**: the local privacy pipeline sits on top of the
Milestone 1 scaffold, protocol, and single-provider network allowlist. Screen
capture, the planner, speech, and the Windows tray app land in later milestones.

Inspired by the open-source Freefall project (MIT).

## Privacy in one paragraph

The only network destination Airborne will ever use is loopback plus the host
of the **one** AI provider you choose. Every outbound HTTP call goes through
`brain/net/egress.py`. Other hosts are blocked and logged. API keys will live
in the OS keychain, never in `config.toml`. See `PRIVACY.md` and `SECURITY.md`.

## Requirements

- Python 3.11 or later
- Windows 11 for the shell that comes in Milestone 5 (PowerShell scripts below)
- macOS 14 or later for the Swift shell in Milestone 9

## Setup on Windows (PowerShell)

```powershell
cd Airborne
.\scripts\setup.ps1
.\scripts\run.ps1
```

`setup.ps1` creates `.venv`, installs pinned dependencies, runs tests, and
installs a local pre-commit secret scan. `run.ps1` prints the current allowlist.
No screen is captured and no provider is contacted.

## Setup on Linux or macOS (for brain tests)

```powershell
python3 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -e ".[dev]"
```

On a Unix shell the same steps are:

```bash
python3 -m venv .venv
.venv/bin/pip install -e ".[dev]"
.venv/bin/pytest
.venv/bin/python -m brain.cli doctor
```

## What is in the tree now

| Path | Role |
| --- | --- |
| `brain/net/egress.py` | Only module allowed to make HTTP calls |
| `brain/net/provider_hosts.py` | Hostnames for OpenAI, Anthropic, Gemini, OpenRouter |
| `brain/privacy/` | Blank password fields, block sensitive apps, redact secrets |
| `brain/privacy/blocklist.toml` | Editable app, keyword, and domain blocklist |
| `protocol/` | Version 1 JSON envelope and message types |
| `config.toml` | Provider names, models, budget, hotkeys. No API keys |
| `tests/` | Allowlist scans plus privacy tests with fake cards, keys, and IBANs |

Until you set `provider.name` in `config.toml`, the allowlist is only
`127.0.0.1`, `::1`, and `localhost`.

## Layout

```
brain/            planner, decision, safety, privacy, providers, net, mcp, replay, vault
shell-windows/    Windows tray, overlay, executor (Milestone 5)
shell-macos/      Swift menu-bar app (Milestone 9)
protocol/         JSON schema and docs
assets/           logo, Keshav sprites, theme
scripts/          setup.ps1, run.ps1, secret scan
tests/
docs/
```

## License

MIT. Copyright Devansh Patel. See `LICENSE` and `NOTICE`.

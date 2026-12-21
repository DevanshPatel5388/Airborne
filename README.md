# Airborne

Airborne is a voice and screen agent. You talk, it watches the screen, and it
acts with the mouse and keyboard. A local brain plans; a native shell captures
the screen and runs commands. The companion cursor on screen is named **Keshav**.

Inspired by the open-source Freefall project (MIT).

## Privacy in one paragraph

The default planner is the free offline **demo**. Optional intelligence comes
only from free provider tiers you enable: Gemini, Groq, OpenRouter `:free`
models, and Cloudflare Workers AI. The only network destination is loopback
plus the hosts of the free providers you enable. Every outbound HTTP call goes through
`brain/net/egress.py`. Passwords, card numbers, Canadian bank numbers, and
other secrets are redacted locally before logs or the provider. Email and
phone redaction is on by default (`redact_contact_info`). The safety gate
confirms financial, destructive, outbound, and permission actions, blocks
credentials and shell commands, and raises trust after a prompt-injection
page. Pause with `Ctrl+Alt+P`. See `PRIVACY.md` and `SECURITY.md`.

## Requirements

- Python 3.11 or later
- Windows 11 for the tray shell
- macOS 14 or later for the Swift shell (`make app` in `shell-macos`)
- Tesseract OCR on PATH for frame redaction. Without it, cloud providers do
  not receive frames. `airborne doctor` reports the Tesseract path or a warning.

## Quick start on Windows (under 20 minutes)

1. Install Python 3.12 and Tesseract OCR.
2. In PowerShell:

```powershell
cd Airborne
.\scripts\setup.ps1
.\scripts\run.ps1
```

3. The Getting started window asks for a free Gemini, Groq, OpenRouter, or Cloudflare key and a free-plan confirmation. Leave the key blank to use the offline demo planner.
4. Practise `Ctrl+Space`, `Ctrl+Alt+P`, and `Ctrl+Alt+M`, then run the self-test from that window.
5. Type a task or hold `Ctrl+Space`, speak, and release. Dry-run plans only. Drive acts after you accept the one-time notice.

`setup.ps1` creates `.venv`, installs pinned dependencies, runs tests, and installs a local pre-commit secret scan. The shell starts the brain itself. Stop everything with tray Quit or `.\.venv\Scripts\airborne.exe stop`.

## Setup on macOS

```bash
python3 -m venv .venv
.venv/bin/pip install -e ".[dev]"
.venv/bin/airborne setup
cd shell-macos && make app
```

## Portable Windows build

```powershell
.\scripts\build.ps1
.\scripts\build.ps1 -StartMenu
```

The build is not code-signed. Windows SmartScreen may warn before the portable
`Airborne.exe` runs. That warning is expected. Speech uses Windows built-in
recognition and SAPI or OneCore voices. Cloud speech stays off unless you turn
on the labelled free-provider toggle.

## Everyday commands

```powershell
.\.venv\Scripts\airborne.exe doctor
.\.venv\Scripts\airborne.exe doctor --live
.\.venv\Scripts\airborne.exe doctor --perf
.\.venv\Scripts\airborne.exe selftest
.\.venv\Scripts\airborne.exe pause
.\.venv\Scripts\airborne.exe resume
.\.venv\Scripts\airborne.exe replay
.\.venv\Scripts\airborne.exe sent
.\.venv\Scripts\airborne.exe serve
.\.venv\Scripts\airborne.exe mcp
.\.venv\Scripts\airborne.exe mcp --stdio
.\.venv\Scripts\python.exe -m airborne_shell.app
```

Hold `Ctrl+Space` to talk once the Windows shell is running. Press `Ctrl+Alt+P`
to pause. Press Esc twice to stop. The shell starts in **dry-run**. Pass
`--drive` only after you explicitly allow Drive mode. The tray can switch
modes, type a request to Keshav, and ask before confirm actions. The first
Windows launch asks for consent before any screen capture.

`.\scripts\run.ps1` opens the window, tray, and Keshav, and starts the brain automatically.

Manual laptop checks are in `docs/laptop-acceptance.md`. Uninstall with `.\scripts\uninstall.ps1`.

## Layout

```
brain/            planner, decision, safety, privacy, providers, net, mcp, replay, vault
shell-windows/    Windows tray, overlay, executor, pause hotkey
shell-macos/      Swift menu-bar app
protocol/         JSON schema and docs
assets/           logo, Keshav sprites, theme
scripts/          setup.ps1, run.ps1, secret scan
tests/
docs/
```

## License

MIT. Copyright Devansh Patel. See `LICENSE` and `NOTICE`.

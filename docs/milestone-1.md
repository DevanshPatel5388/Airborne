# Milestone 1

Scaffold, protocol, config, and the single-provider egress allowlist.

## Run

Windows PowerShell:

```powershell
.\scripts\setup.ps1
.\scripts\run.ps1
.\.venv\Scripts\python.exe -m pytest
```

## Tests that must pass

- Other hosts are blocked when no provider is selected.
- Selecting OpenAI allows `api.openai.com` and still blocks Anthropic, Gemini, and OpenRouter.
- A redirect to a foreign host is blocked.
- Only `brain/net/egress.py` imports an HTTP client.
- Source files contain no stray hard-coded external URLs.
- The secret scan is clean.

## Next

Milestone 2 added the privacy pipeline. See `docs/milestone-2.md`.

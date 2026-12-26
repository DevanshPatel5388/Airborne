# Egress audit

Airborne must not send screen, voice, keys, or update checks to the upstream
Freefall author. Runtime destinations are listed here.

## First audit

| Destination | What was sent | Action |
| --- | --- | --- |
| `walidboulanouar/airborne` via `api.github.com` | Update check User-Agent only, no screen or voice | Moved to `DevanshPatel5388/Airborne` |
| `github.com/walidboulanouar/freefall` and `walidboulanouar.github.io/freefall` | Installer and docs downloads | Moved to `DevanshPatel5388/Airborne` |
| Chosen AI provider | Screen, task text, and voice when that provider is selected | Kept. This is the only place user content goes |
| OpenRouter or Vercel model list | No key, no screen | Kept, only when that catalog is requested |
| Hugging Face | Public speech-model files, only when you install a local speech model | Kept as a download. No screen or voice is sent |
| Loopback brain | Local session | Kept |

## Re-audit

Run:

```bash
python3 scripts/egress_audit.py
```

The check fails if runtime code still names Walid, or if it names a host that is not an AI provider, loopback, the Airborne GitHub repo, or the speech-model download.

That script only searches the source for names. What a running brain can reach is
limited by `src/airborne/shield/net.py`: this computer, the hosts of the services
in the config, and GitHub or a model download only while you ask for it.
`tests/test_shield_net.py` checks refusals, redirects and that no other module
opens a connection.

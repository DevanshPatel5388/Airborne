# Privacy

Airborne is built so that screen, voice, and text stay on your machine except
for the one AI provider you choose.

## What Milestone 1 does today

- No screen capture, microphone, or clipboard access is implemented yet.
- No payload is sent to any AI provider.
- `brain/net/egress.py` already enforces the destination rule that later
  milestones must use: loopback (`127.0.0.1`, `::1`, `localhost`) plus the
  host of the single provider named in `config.toml`.
- If no provider is selected, every non-loopback host is blocked.
- Redirects to a different host are blocked.
- HTTP proxy environment variables are ignored.

## What will be sent later

When a provider is configured and a session is running, Airborne will send
that provider:

- Your request text
- Redacted screen frames (changed frames only, downscaled)
- Accessibility text after local redaction
- Push-to-talk audio only if you turn on cloud speech; OS speech is the default

## What is never sent

- API keys (OS keychain only)
- Password field contents
- Frames or audio while paused
- Traffic to analytics, crash reporters, CDNs, font hosts, or update servers
- Anything to Airborne's authors

A local "What was sent" panel arrives in Milestone 7 so you can audit every
payload after redaction.

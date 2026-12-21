# Privacy

Airborne keeps screen, voice, and text on your machine except for the one AI
provider you choose.

## What is sent

When a provider is configured and a session is running, that provider may
receive:

- Your request text
- Redacted screen frames (changed frames only, downscaled)
- Accessibility text after local redaction
- Push-to-talk audio only if you turn on the labelled cloud-speech toggle

OS speech-to-text and text-to-speech are the default and stay on the machine.

## What is never sent

- API keys (OS keychain only)
- Password field contents
- Frames or audio while paused
- Payloads that still contain card numbers, keys, IBANs, labeled passwords,
  Canadian transit, institution, or account numbers, or other redacted secrets
- Email addresses and phone numbers while `redact_contact_info` is on (the default)
- Screen frames sent to a cloud provider when Tesseract is missing
- Traffic to analytics, crash reporters, CDNs, font hosts, or update servers
- Anything to Airborne's authors

## Local controls

- `Ctrl+Alt+P` stops capture and microphone input in the shell process.
- Auto-pause can trigger on password fields and blocklisted apps.
- `airborne sent` shows the local What-was-sent log after redaction.
- Screenshots in logs are off by default. Retention defaults to 24 hours.
- `redact_contact_info` in `config.toml` and the shell Settings screen turns
  email and phone redaction on or off. The default is on.
- If Tesseract is missing, frame redaction is off and cloud providers receive
  redacted accessibility text only. Local and demo planners may still use frames.

The editable blocklist lives in `brain/privacy/blocklist.toml`.

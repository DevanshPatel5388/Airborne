# Privacy

Airborne is built so that screen, voice, and text stay on your machine except
for the one AI provider you choose.

## What the privacy pipeline does today

Every frame and text payload is meant to pass through `brain.privacy.filter_payload`
before it can reach a provider or a local log:

- Password and secure fields (`IsPassword`, `AXSecureTextField`) are blanked
  on the frame, and their values are stripped from accessibility text.
- If a blocklisted app or site is focused or visible, the whole frame becomes
  a black **Protected** placeholder and actions in that window pause.
- Local OCR (Tesseract when installed) plus regexes redact card numbers
  (Luhn), CVV, IBAN, SIN/SSN, one-time codes, API keys, JWTs, private keys,
  and values next to words such as password, PIN, and account number.
- The same text redaction applies to accessibility text, clipboard contents
  (only when a paste command is issued), per-app notes, and tool output.
- Private mode keeps only the chosen app's windows.

No screen capture or provider client is wired yet. The pipeline is tested with
synthetic frames.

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

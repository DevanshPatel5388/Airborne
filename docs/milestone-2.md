# Milestone 2

Local privacy pipeline: secure-field blanking, blocklist, OCR and regex
redaction, and text redaction.

## Run

Windows PowerShell:

```powershell
.\scripts\setup.ps1
.\.venv\Scripts\python.exe -m pytest
```

Install Tesseract OCR if you want live frame OCR. Tests inject OCR spans, so
they pass without Tesseract. On Windows, install Tesseract from its official
installer and keep `tesseract.exe` on PATH.

## Tests that must pass

- Fake card numbers, API keys, JWTs, and IBANs are stripped from text.
- Password field values are blanked on the frame and omitted from accessibility text.
- A banking or password-manager window becomes a black Protected placeholder.
- A mock provider payload that includes a card, a password field, and a banking
  window contains none of those secrets.

## Next

Wait for review, then Milestone 3: providers, keychain, and the first-run wizard.

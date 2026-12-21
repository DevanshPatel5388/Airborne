# Windows setup

```powershell
cd Airborne
.\scripts\setup.ps1
.\.venv\Scripts\airborne.exe setup
.\.venv\Scripts\python.exe -m airborne_shell.app
```

The default planner is the free offline demo. Hold `Ctrl+Space` to talk.
Turn on **Live talk** from the tray to keep listening. No paid API key is
required.
```

Grant no extra network destinations. The only provider host is the one you
pick in the wizard.

Optional: install Tesseract OCR and keep `tesseract.exe` on PATH.

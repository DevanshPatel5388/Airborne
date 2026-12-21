# Windows setup

```powershell
cd Airborne
.\scripts\setup.ps1
.\.venv\Scripts\airborne.exe setup
.\.venv\Scripts\python.exe -m airborne_shell.app
```

Grant no extra network destinations. The only provider host is the one you
pick in the wizard.

Optional: install Tesseract OCR and keep `tesseract.exe` on PATH.

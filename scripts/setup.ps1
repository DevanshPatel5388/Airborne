#Requires -Version 5.1
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

Write-Host "Airborne setup (Windows)"
Write-Host "Creating virtual environment in .venv"

$Python = Get-Command python -ErrorAction SilentlyContinue
if (-not $Python) {
    $Python = Get-Command py -ErrorAction SilentlyContinue
}
if (-not $Python) {
    throw "Python 3.11 or later is required. Install it from python.org, then re-run this script."
}

if (-not (Test-Path ".venv")) {
    & $Python.Source -m venv .venv
}

$VenvPython = Join-Path $Root ".venv\Scripts\python.exe"
& $VenvPython -m pip install --upgrade "pip==25.3"
& $VenvPython -m pip install -e ".[dev,windows]"

$HookDir = Join-Path $Root ".git\hooks"
if (Test-Path $HookDir) {
    $HookPath = Join-Path $HookDir "pre-commit"
    @"
#!/bin/sh
python scripts/secret_scan.py
"@ | Set-Content -Path $HookPath -Encoding ascii
    Write-Host "Installed local pre-commit secret scan."
}

Write-Host "Running tests"
& $VenvPython -m pytest
& $VenvPython scripts\secret_scan.py

Write-Host "Optional: install Tesseract OCR and keep tesseract.exe on PATH for live frame redaction."
Write-Host "Setup complete. Next: .\scripts\run.ps1"

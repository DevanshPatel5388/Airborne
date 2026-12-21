#Requires -Version 5.1
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$VenvPython = Join-Path $Root ".venv\Scripts\python.exe"
if (-not (Test-Path $VenvPython)) {
    throw "Virtual environment missing. Run .\scripts\setup.ps1 first."
}

Write-Host "Airborne: brain doctor (no screen capture yet)"
& $VenvPython -m brain.cli doctor
Write-Host "Privacy pipeline is in brain/privacy. Run pytest to exercise redaction."

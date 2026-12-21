#Requires -Version 5.1
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$VenvPython = Join-Path $Root ".venv\Scripts\python.exe"
if (-not (Test-Path $VenvPython)) {
    throw "Virtual environment missing. Run .\scripts\setup.ps1 first."
}

Write-Host "Airborne doctor"
& $VenvPython -m brain.cli doctor
Write-Host "Start the Windows shell with: .\.venv\Scripts\python.exe -m airborne_shell.app"

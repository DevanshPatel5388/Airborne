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
$Desktop = [Environment]::GetFolderPath("Desktop")
$Shortcut = Join-Path $Desktop "Airborne.lnk"
if (-not (Test-Path $Shortcut)) {
    $Shell = New-Object -ComObject WScript.Shell
    $Link = $Shell.CreateShortcut($Shortcut)
    $Link.TargetPath = $VenvPython
    $Link.Arguments = "-m airborne_shell.app"
    $Link.WorkingDirectory = $Root
    $Link.Save()
}

Write-Host "Starting the Windows shell"
& $VenvPython -m airborne_shell.app

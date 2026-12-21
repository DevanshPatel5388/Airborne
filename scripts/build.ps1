# Portable Windows build. No paid code signing.
# SmartScreen may warn because the build is unsigned. That warning is expected.
param(
    [switch]$StartMenu
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

if (-not (Test-Path ".\.venv\Scripts\python.exe")) {
    python -m venv .venv
}
.\.venv\Scripts\python.exe -m pip install -e ".[windows,build]"
.\.venv\Scripts\python.exe -m PyInstaller --noconfirm --clean --windowed --name Airborne `
    --paths . --paths shell-windows `
    --add-data "assets;assets" `
    --add-data "config.toml;." `
    --add-data "brain\privacy\blocklist.toml;brain\privacy" `
    --hidden-import brain --hidden-import airborne_shell `
    shell-windows\airborne_shell\app.py

$Dist = Join-Path $Root "dist\Airborne"
if (Test-Path ".\dist\Airborne.zip") {
    Remove-Item ".\dist\Airborne.zip"
}
Compress-Archive -Path $Dist -DestinationPath ".\dist\Airborne.zip"

if ($StartMenu) {
    $Programs = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
    $Shortcut = Join-Path $Programs "Airborne.lnk"
    $Shell = New-Object -ComObject WScript.Shell
    $Link = $Shell.CreateShortcut($Shortcut)
    $Link.TargetPath = Join-Path $Dist "Airborne.exe"
    $Link.WorkingDirectory = $Dist
    $Link.Save()
}

Write-Host "Portable build: dist\Airborne and dist\Airborne.zip"
Write-Host "This build is not code-signed. Windows SmartScreen may warn before it runs."

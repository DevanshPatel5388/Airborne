#Requires -Version 5.1
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$Data = Join-Path $env:APPDATA "Airborne"
$Dist = Join-Path $Root "dist"

Write-Host "This removes the portable build, Airborne data, and stored free keys."
$answer = Read-Host "Type YES to continue"
if ($answer -ne "YES") {
    Write-Host "Uninstall cancelled."
    exit 0
}

if (Test-Path $Dist) {
    Remove-Item -Recurse -Force $Dist
}
if (Test-Path $Data) {
    Remove-Item -Recurse -Force $Data
}

$listed = cmdkey /list
foreach ($line in $listed) {
    if ($line -match "Target:\s*(.+)$") {
        $target = $Matches[1].Trim()
        if ($target -match "Airborne|gemini|groq|openrouter|cloudflare|provider-api-key") {
            cmdkey /delete:$target 2>$null | Out-Null
        }
    }
}

$Shortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Airborne.lnk"
if (Test-Path $Shortcut) {
    Remove-Item -Force $Shortcut
}

Write-Host "Airborne was removed."

#Requires -Version 5.1
# Start Airborne from a source checkout on Windows 11.
# Needs Python 3.11+ and Rust (rustup). The first run builds the Windows client.
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$Py = "python"
$PyArgs = @()
if (Get-Command py -ErrorAction SilentlyContinue) {
    $Py = "py"
    $PyArgs = @("-3")
    # Tested versions first; a newer Python may lack ready-made packages.
    $Installed = (& py -0 | Out-String)
    foreach ($v in "3.12", "3.13", "3.11") {
        if ($Installed -match [regex]::Escape($v)) { $PyArgs = @("-$v"); break }
    }
}

if (-not (Test-Path ".\.venv\Scripts\python.exe")) {
    & $Py @PyArgs -m venv .venv
}
& .\.venv\Scripts\python.exe -m pip install -e ".[dev]"
if ($LASTEXITCODE -ne 0) { throw "Installing the Python packages failed. The reason is above." }

$Client = Join-Path $Root "clients\target\release\airborne-windows.exe"
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust is missing. Install it from https://rustup.rs, then run this script again."
}
# Every start: after an update, an older client would not hide what the new
# one hides. Nothing is rebuilt when nothing changed.
cargo build --locked --release --manifest-path clients\Cargo.toml -p airborne-windows
if ($LASTEXITCODE -ne 0) { throw "Building the Windows client failed. The reason is above." }

# A fresh token per start: the brain serves only this window, and the client
# sends nothing to a program that cannot prove it is that brain.
$TokenBytes = New-Object byte[] 32
$Random = [System.Security.Cryptography.RandomNumberGenerator]::Create()
$Random.GetBytes($TokenBytes)
$Random.Dispose()
$env:AIRBORNE_OWNER_TOKEN = -join ($TokenBytes | ForEach-Object { $_.ToString("x2") })
$env:AIRBORNE_OWNER_BRAIN = "ws://127.0.0.1:8765/v1/session"
# No --provider: your config file decides, else Gemini when GEMINI_API_KEY is
# set, else the demo planner (src/airborne/shield/free.py).
$Brain = Start-Process -FilePath ".\.venv\Scripts\python.exe" -ArgumentList "-m","airborne.cli","serve","--only-named-hosted" -PassThru -WindowStyle Minimized
try {
    $ready = $false
    for ($i = 0; $i -lt 40; $i++) {
        Start-Sleep -Seconds 1
        & $Client --fake | Out-Null
        if ($LASTEXITCODE -eq 0) { $ready = $true; break }
    }
    if (-not $ready) { throw "The brain did not start." }

    Write-Host "Airborne is ready. Demo planner needs no key. Esc twice stops a task."
    Write-Host "For a real planner, set GEMINI_API_KEY before starting."
    while ($true) {
        $task = Read-Host "What should Airborne do?"
        if (-not $task) { continue }
        $mode = Read-Host "Mode [dry-run, background, guide, drive]"
        if (-not $mode) { $mode = "dry-run" }
        $run = @("--text", $task, "--mode", $mode, "--confirm", "ask")
        if ($mode -eq "background") {
            $app = Read-Host "App executable, for example notepad"
            $run += @("--private", $app)
        }
        if ($mode -eq "drive") {
            $allow = Read-Host "Drive moves the real mouse and keyboard. Type YES to allow"
            if ($allow -ne "YES") { continue }
            $run += "--allow-drive"
        }
        & $Client @run
    }
} finally {
    Remove-Item Env:AIRBORNE_OWNER_TOKEN, Env:AIRBORNE_OWNER_BRAIN -ErrorAction SilentlyContinue
    if ($Brain -and -not $Brain.HasExited) {
        Stop-Process -Id $Brain.Id -Force
    }
}

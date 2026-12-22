#Requires -Version 5.1
# Start Airborne from a source checkout on Windows 11.
# Needs Python 3.11+ and Rust (rustup). The first run builds the Windows client.
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$Python = Get-Command py -ErrorAction SilentlyContinue
if ($Python) {
    $Py = "py"
    $PyArgs = @("-3")
} else {
    $Py = "python"
    $PyArgs = @()
}

if (-not (Test-Path ".\.venv\Scripts\python.exe")) {
    & $Py @PyArgs -m venv .venv
}
& .\.venv\Scripts\python.exe -m pip install -e ".[dev]"

$Client = Join-Path $Root "clients\target\release\airborne-windows.exe"
if (-not (Test-Path $Client)) {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw "Rust is missing. Install it from https://rustup.rs, then run this script again."
    }
    cargo build --locked --release --manifest-path clients\Cargo.toml -p airborne-windows
}

$TokenBytes = New-Object byte[] 32
[System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($TokenBytes)
$env:AIRBORNE_OWNER_TOKEN = -join ($TokenBytes | ForEach-Object { $_.ToString("x2") })
$Provider = "fake:demo"
if ($env:GEMINI_API_KEY) { $Provider = "gemini:gemini-3.6-flash" }
$Brain = Start-Process -FilePath ".\.venv\Scripts\python.exe" -ArgumentList "-m","airborne.cli","serve","--provider",$Provider,"--decider","local" -PassThru -WindowStyle Minimized
try {
    $ready = $false
    for ($i = 0; $i -lt 40; $i++) {
        Start-Sleep -Seconds 1
        & $Client --fake | Out-Null
        if ($LASTEXITCODE -eq 0) { $ready = $true; break }
    }
    if (-not $ready) { throw "The brain did not start." }

    Write-Host "Airborne is ready. Demo planner needs no key. Esc twice stops a task."
    Write-Host "Set a model key in the environment before starting if you want a real planner."
    while ($true) {
        $task = Read-Host "What should Airborne do?"
        if (-not $task) { continue }
        $mode = Read-Host "Mode [dry-run, background, guide, drive]"
        if (-not $mode) { $mode = "dry-run" }
        $args = @("--text", $task, "--mode", $mode, "--confirm", "ask")
        if ($mode -eq "background") {
            $app = Read-Host "App executable, for example notepad"
            $args += @("--private", $app)
        }
        if ($mode -eq "drive") {
            $allow = Read-Host "Drive moves the real mouse and keyboard. Type YES to allow"
            if ($allow -ne "YES") { continue }
            $args += "--allow-drive"
        }
        & $Client @args
    }
} finally {
    if ($Brain -and -not $Brain.HasExited) {
        Stop-Process -Id $Brain.Id -Force
    }
}

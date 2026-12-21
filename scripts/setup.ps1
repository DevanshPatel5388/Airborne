#Requires -Version 5.1
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

function Get-PythonVersion([string]$Exe) {
    $text = & $Exe -c "import sys; print(f'{sys.version_info[0]}.{sys.version_info[1]}')"
    return $text.Trim()
}

function Test-SupportedVersion([string]$Version) {
    $parts = $Version.Split(".")
    $major = [int]$parts[0]
    $minor = [int]$parts[1]
    return ($major -eq 3 -and $minor -ge 11 -and $minor -le 13)
}

function Find-SupportedPython {
    $candidates = @()
    foreach ($tag in @("3.13", "3.12", "3.11")) {
        $launcher = Get-Command py -ErrorAction SilentlyContinue
        if ($launcher) {
            $found = & py "-$tag" -c "import sys; print(sys.executable)" 2>$null
            if ($LASTEXITCODE -eq 0 -and $found) { $candidates += $found.Trim() }
        }
    }
    if (-not $candidates) {
        $python = Get-Command python -ErrorAction SilentlyContinue
        if ($python) { $candidates += $python.Source }
    }
    foreach ($exe in $candidates) {
        try {
            $version = Get-PythonVersion $exe
            if (Test-SupportedVersion $version) {
                return @{ Exe = $exe; Version = $version }
            }
        } catch {
        }
    }
    return $null
}

Write-Host "Airborne setup (Windows)"

$selected = Find-SupportedPython
if (-not $selected) {
    throw "Python 3.11, 3.12, or 3.13 is required. Python 3.14 is not supported. Install Python 3.12, then re-run this script."
}
Write-Host "Using Python $($selected.Version)"

if (Test-Path ".venv\Scripts\python.exe") {
    $venvVersion = Get-PythonVersion ".\.venv\Scripts\python.exe"
    if (-not (Test-SupportedVersion $venvVersion)) {
        throw "The existing .venv uses Python $venvVersion, which is not supported. Delete the .venv folder and re-run setup with Python 3.12."
    }
} else {
    Write-Host "Creating virtual environment in .venv with Python $($selected.Version)"
    & $selected.Exe -m venv .venv
    if ($LASTEXITCODE -ne 0) { throw "Could not create .venv" }
}

$VenvPython = Join-Path $Root ".venv\Scripts\python.exe"
& $VenvPython -m pip install --upgrade "pip==25.3"
if ($LASTEXITCODE -ne 0) { throw "pip upgrade failed" }
& $VenvPython -m pip install -e ".[dev,windows]"
if ($LASTEXITCODE -ne 0) { throw "Dependency install failed" }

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
if ($LASTEXITCODE -ne 0) { throw "Tests failed" }
& $VenvPython scripts\secret_scan.py
if ($LASTEXITCODE -ne 0) { throw "Secret scan failed" }

$tesseract = Get-Command tesseract -ErrorAction SilentlyContinue
$defaultTesseract = "C:\Program Files\Tesseract-OCR\tesseract.exe"
if (-not $tesseract -and (Test-Path $defaultTesseract)) {
    Write-Host "Tesseract is installed but not on PATH. Add it with:"
    Write-Host '[Environment]::SetEnvironmentVariable("Path", $env:Path + ";C:\Program Files\Tesseract-OCR", "User")'
} elseif (-not $tesseract) {
    Write-Host "Optional: install Tesseract OCR and keep tesseract.exe on PATH for live frame redaction."
}

Write-Host "Setup complete. Next: .\scripts\run.ps1"

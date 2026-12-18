<#
.SYNOPSIS
    Installs winux.exe to your user directory, adds it to PATH, and optionally
    registers a Windows Terminal profile.
#>
param(
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\winux",
    [switch]$SkipTerminalProfile,
    [switch]$CreateRc
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Split-Path -Parent $ScriptDir

$ExeCandidates = @(
    (Join-Path $RepoRoot "target\release\winux.exe"),
    (Join-Path $ScriptDir "winux.exe"),
    (Join-Path $RepoRoot "winux.exe")
)

$SourceExe = $ExeCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $SourceExe) {
    Write-Error "winux.exe not found. Run 'cargo build --release' first."
    exit 1
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
$DestExe = Join-Path $InstallDir "winux.exe"
Copy-Item -Force $SourceExe $DestExe
Write-Host "Installed: $DestExe" -ForegroundColor Green

# Copy default mappings.toml into ~/.config/winux/ if not already present
$ConfigDir = Join-Path $env:USERPROFILE ".config\winux"
$SourceMappings = Join-Path $RepoRoot "config\mappings.toml"
if (Test-Path $SourceMappings) {
    New-Item -ItemType Directory -Force -Path $ConfigDir | Out-Null
    $DestMappings = Join-Path $ConfigDir "mappings.toml"
    if (-not (Test-Path $DestMappings)) {
        Copy-Item $SourceMappings $DestMappings
        Write-Host "Copied default mappings: $DestMappings" -ForegroundColor Green
    }
}

# Add InstallDir to user PATH
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $UserPath) { $UserPath = "" }
$Parts = $UserPath -split ";" | Where-Object { $_ -ne "" }
if ($Parts -notcontains $InstallDir) {
    $NewPath = ($Parts + $InstallDir) -join ";"
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    Write-Host "Added $InstallDir to user PATH. Restart your terminal to pick it up." -ForegroundColor Green
} else {
    Write-Host "$InstallDir is already on user PATH." -ForegroundColor Yellow
}

# Optionally create starter ~/.winuxrc
if ($CreateRc) {
    $RcPath = Join-Path $env:USERPROFILE ".winuxrc"
    if (-not (Test-Path $RcPath)) {
        @"
# winux startup configuration
alias ll='ls -la --color=auto'
alias la='ls -a --color=auto'
alias l='ls -lh --color=auto'
alias cls='clear'
alias ..='cd ..'
alias ...='cd ../..'
export EDITOR='nano'
"@ | Set-Content -Path $RcPath -Encoding UTF8
        Write-Host "Created starter config: $RcPath" -ForegroundColor Green
    }
}

# Ensure winget (Microsoft App Installer) is available for `apt`
$WingetCmd = Get-Command winget -ErrorAction SilentlyContinue
if ($WingetCmd) {
    $WgVer = & $WingetCmd.Source --version 2>$null
    Write-Host "winget detected: $WgVer ($($WingetCmd.Source))" -ForegroundColor Green
} else {
    Write-Host "winget not found. Installing Microsoft App Installer (winget)..." -ForegroundColor Yellow
    try {
        $TmpBundle = Join-Path $env:TEMP "Microsoft.DesktopAppInstaller.msixbundle"
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest -Uri "https://aka.ms/getwinget" -OutFile $TmpBundle -UseBasicParsing
        Add-AppxPackage -Path $TmpBundle
        Remove-Item -Force $TmpBundle -ErrorAction SilentlyContinue
        Write-Host "Installed winget (App Installer) successfully." -ForegroundColor Green
    } catch {
        Write-Warning "Could not install winget automatically: $_"
        Write-Host "You can install it manually from the Microsoft Store ('App Installer') or https://github.com/microsoft/winget-cli/releases" -ForegroundColor Yellow
    }
}

# Optionally register Windows Terminal profile
if (-not $SkipTerminalProfile) {
    $WtCandidates = @(
        (Join-Path $env:LOCALAPPDATA "Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json"),
        (Join-Path $env:LOCALAPPDATA "Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json"),
        (Join-Path $env:LOCALAPPDATA "Microsoft\Windows Terminal\settings.json")
    )
    $WtSettings = $WtCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($WtSettings) {
        try {
            $Json = Get-Content -Raw $WtSettings | ConvertFrom-Json
            $Guid = "{7c4d9f1a-3b2e-4f88-9a51-winux0000001}"
            $Exists = $Json.profiles.list | Where-Object { $_.name -eq "winux" }
            if (-not $Exists) {
                $ProfileObj = [PSCustomObject]@{
                    guid        = $Guid
                    name        = "winux"
                    commandline = $DestExe
                    startingDirectory = "%USERPROFILE%"
                }
                $Json.profiles.list += $ProfileObj
                Copy-Item $WtSettings "$WtSettings.bak" -Force
                $Json | ConvertTo-Json -Depth 16 | Set-Content -Path $WtSettings -Encoding UTF8
                Write-Host "Registered Windows Terminal profile 'winux' (backup: $WtSettings.bak)" -ForegroundColor Green
            } else {
                Write-Host "Windows Terminal profile 'winux' already exists." -ForegroundColor Yellow
            }
        } catch {
            Write-Warning "Could not update Windows Terminal settings.json: $_"
        }
    } else {
        Write-Host "Windows Terminal settings.json not found; skipping profile registration." -ForegroundColor Yellow
    }
}

Write-Host "`nDone! Run 'winux' to start." -ForegroundColor Cyan

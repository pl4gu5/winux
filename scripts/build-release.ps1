<#
.SYNOPSIS
    Builds release winux.exe (with embedded icon), standalone winux-setup.exe installer,
    and clean source code zip into dist/.
#>
param(
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $RepoRoot

$DistDir = Join-Path $RepoRoot "dist"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

Write-Host "==> Building winux.exe (release with embedded icon)..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }

Write-Host "==> Compiling standalone winux-setup.exe installer..." -ForegroundColor Cyan
$Csc = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (-not (Test-Path $Csc)) { throw "csc.exe not found at $Csc" }

$SetupExe = Join-Path $DistDir "winux-setup.exe"
& $Csc /nologo /target:winexe /optimize+ `
    /win32icon:"assets\winux.ico" `
    /out:"$SetupExe" `
    /resource:"target\release\winux.exe,winux.exe" `
    /resource:"assets\winux.ico,winux.ico" `
    /resource:"config\mappings.toml,mappings.toml" `
    /resource:"config\winuxrc.example,winuxrc.example" `
    "installer\WinuxInstaller.cs"
if ($LASTEXITCODE -ne 0) { throw "csc.exe installer build failed" }

Write-Host "==> Packaging clean source archive..." -ForegroundColor Cyan
$StageDir = Join-Path $env:TEMP "winux-v$Version-source"
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

$Items = @(".github", "assets", "config", "docs", "installer", "scripts", "src", "tests",
           "build.rs", "Cargo.toml", "Cargo.lock", "README.md", "LICENSE",
           "CHANGELOG.md", "CONTRIBUTING.md", "SECURITY.md", ".gitignore")
foreach ($item in $Items) {
    $src = Join-Path $RepoRoot $item
    if (Test-Path $src) {
        Copy-Item -Recurse -Force $src (Join-Path $StageDir $item)
    }
}

$SourceZip = Join-Path $DistDir "winux-v$Version-source.zip"
if (Test-Path $SourceZip) { Remove-Item -Force $SourceZip }
Compress-Archive -Path "$StageDir\*" -DestinationPath $SourceZip -CompressionLevel Optimal
Remove-Item -Recurse -Force $StageDir

Write-Host "`nBuild complete:" -ForegroundColor Green
Get-ChildItem $DistDir | Select-Object Name, @{Name='SizeMB';Expression={[math]::Round($_.Length/1MB,2)}}

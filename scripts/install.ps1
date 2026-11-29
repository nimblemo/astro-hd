<#
.SYNOPSIS
Installs the prebuilt astro-hd binary from GitHub Releases.

.DESCRIPTION
Downloads the Windows x86_64 binary for the requested release, verifies its
SHA-256 checksum and installs it as astro-hd.exe.

.PARAMETER Version
Release tag, e.g. v0.6.0. Defaults to the latest release.

.PARAMETER InstallDir
Target directory. Defaults to %LOCALAPPDATA%\astro-hd.

.PARAMETER NoPathUpdate
Skip adding InstallDir to the user PATH.

.EXAMPLE
irm https://raw.githubusercontent.com/nimblemo/astro-hd/main/scripts/install.ps1 | iex

.EXAMPLE
.\install.ps1 -Version v0.6.0 -InstallDir C:\Tools\astro-hd
#>
[CmdletBinding()]
param(
    [string]$Version = "latest",
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "astro-hd"),
    [switch]$NoPathUpdate
)

$ErrorActionPreference = "Stop"
$Repo = "nimblemo/astro-hd"
$App = "astro-hd"
$Headers = @{ "User-Agent" = "astro-hd-install" }

$Arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
if (-not $Arch) {
    try { $Arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() } catch { $Arch = "unknown" }
}

switch ($Arch.ToUpperInvariant()) {
    "AMD64" { $Target = "x86_64-pc-windows-msvc" }
    "X64" { $Target = "x86_64-pc-windows-msvc" }
    default { throw "No prebuilt binary for architecture '$Arch'; only x86_64-pc-windows-msvc is published." }
}

if (-not $PSBoundParameters.ContainsKey("InstallDir")) {
    # Re-running the script updates the binary in place.
    $Existing = Get-Command $App -ErrorAction SilentlyContinue
    if ($Existing) { $InstallDir = Split-Path -Parent $Existing.Source }
}

if ($Version -eq "latest") {
    $Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $Headers
    $Version = $Release.tag_name
    if (-not $Version) { throw "Could not resolve the latest release tag." }
}

$Dest = Join-Path $InstallDir "$App.exe"
$CurrentVersion = $null
if (Test-Path $Dest) {
    $Output = & $Dest --version 2>$null
    if ($LASTEXITCODE -eq 0 -and $Output) {
        $CurrentVersion = (($Output -join " ").Trim()) -replace "^$App\s+", ""
    }
}

if ($CurrentVersion -eq $Version.TrimStart("v")) {
    Write-Host "$App $Version is already installed at $Dest"
}
else {
    if ($CurrentVersion) {
        Write-Host "updating $App $CurrentVersion -> $Version at $Dest"
    }
    else {
        Write-Host "installing $App $Version to $Dest"
    }

    $Name = "$App-$Version-$Target.exe"
    $Base = "https://github.com/$Repo/releases/download/$Version"
    $TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("astro-hd-install-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $TmpDir | Out-Null

    try {
        $Binary = Join-Path $TmpDir $Name
        $Checksum = Join-Path $TmpDir "$Name.sha256"

        Invoke-WebRequest -Uri "$Base/$Name" -OutFile $Binary -UseBasicParsing
        Invoke-WebRequest -Uri "$Base/$Name.sha256" -OutFile $Checksum -UseBasicParsing

        $Expected = ((Get-Content $Checksum -Raw).Trim() -split '\s+')[0].ToUpperInvariant()
        $Actual = (Get-FileHash -Path $Binary -Algorithm SHA256).Hash.ToUpperInvariant()
        if ($Actual -ne $Expected) { throw "Checksum mismatch for $Name" }

        New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
        try {
            Move-Item -Path $Binary -Destination $Dest -Force
        }
        catch {
            throw "Could not replace $Dest - close any running astro-hd process and retry."
        }
    }
    finally {
        Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($CurrentVersion) {
        Write-Host "updated $App $CurrentVersion -> $Version at $Dest"
    }
    else {
        Write-Host "installed $App $Version at $Dest"
    }
}

if (-not $NoPathUpdate) {
    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $Entries = @($UserPath -split ";" | Where-Object { $_ })
    if ($Entries -notcontains $InstallDir) {
        $NewPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
        [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
        Write-Host "added $InstallDir to the user PATH (restart your terminal to pick it up)"
    }
    if (($env:Path -split ";") -notcontains $InstallDir) {
        $env:Path = "$env:Path;$InstallDir"
    }
}

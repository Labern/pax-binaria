#Requires -Version 5.1
<#
.SYNOPSIS
  Windows dev-machine bootstrap. Safe to re-run: anything already installed is skipped.

.DESCRIPTION
  Installs the toolchain used to port and test apps on Windows, and turns on
  developer settings. Self-elevates (one UAC prompt). Logs to <DevRoot>\setup-log.txt
  and writes a machine-readable summary to <DevRoot>\setup-status.json.

.PARAMETER WithDocker          Also install Docker Desktop (uses WSL 2).
.PARAMETER WithSwift           Also install the Swift toolchain.
.PARAMETER DefenderExclusion   Exclude DevRoot from Microsoft Defender real-time scanning (faster builds,
                               but files there are no longer scanned). Off unless passed.
.PARAMETER DevRoot             Where code lives. Default C:\dev.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File C:\dev\windows-setup\setup.ps1
#>
[CmdletBinding()]
param(
    [switch]$WithDocker,
    [switch]$WithSwift,
    [switch]$DefenderExclusion,
    [string]$DevRoot = 'C:\dev'
)

$ErrorActionPreference = 'Continue'

# ---------------------------------------------------------------- elevation
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-DevRoot', "`"$DevRoot`"")
    if ($WithDocker)        { $argList += '-WithDocker' }
    if ($WithSwift)         { $argList += '-WithSwift' }
    if ($DefenderExclusion) { $argList += '-DefenderExclusion' }
    Write-Host 'Requesting administrator rights (approve the UAC prompt)...' -ForegroundColor Yellow
    try {
        Start-Process -FilePath 'powershell.exe' -Verb RunAs -ArgumentList $argList -ErrorAction Stop
        Write-Host "Setup is running in a new administrator window. Log: $DevRoot\setup-log.txt"
    } catch {
        Write-Host "Elevation was declined or failed: $($_.Exception.Message)" -ForegroundColor Red
        exit 1
    }
    exit 0
}

# ---------------------------------------------------------------- logging
New-Item -ItemType Directory -Force -Path $DevRoot | Out-Null
$LogPath    = Join-Path $DevRoot 'setup-log.txt'
$StatusPath = Join-Path $DevRoot 'setup-status.json'
Start-Transcript -Path $LogPath -Append | Out-Null

$Results = [ordered]@{}
$script:RebootNeeded = $false

function Write-Step([string]$msg) { Write-Host "`n=== $msg ===" -ForegroundColor Cyan }
function Set-Result([string]$name, [string]$status, [string]$detail = '') {
    $Results[$name] = [ordered]@{ status = $status; detail = $detail }
    $color = switch -Wildcard ($status) { 'ok*' { 'Green' } 'already' { 'DarkGray' } 'skipped' { 'DarkGray' } default { 'Red' } }
    Write-Host ("[{0}] {1} {2}" -f $status, $name, $detail) -ForegroundColor $color
}
function Write-Status {
    $obj = [ordered]@{
        finished     = (Get-Date).ToString('s')
        rebootNeeded = $script:RebootNeeded
        results      = $Results
    }
    $obj | ConvertTo-Json -Depth 5 | Set-Content -Path $StatusPath -Encoding UTF8
}
function Update-SessionPath {
    $machine = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $user    = [Environment]::GetEnvironmentVariable('Path', 'User')
    $env:Path = "$machine;$user"
}

# ---------------------------------------------------------------- winget
Write-Step 'winget'
if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
    try {
        Write-Host 'winget missing; installing App Installer...'
        $tmp = Join-Path $env:TEMP 'AppInstaller.msixbundle'
        Invoke-WebRequest -UseBasicParsing -Uri 'https://aka.ms/getwinget' -OutFile $tmp
        Add-AppxPackage -Path $tmp
        Set-Result 'winget' 'ok'
    } catch {
        Set-Result 'winget' 'FAILED' $_.Exception.Message
        Write-Status; Stop-Transcript | Out-Null; exit 1
    }
} else {
    Set-Result 'winget' 'already' (winget --version)
}
winget source update --disable-interactivity | Out-Null

# Exit codes winget uses for "nothing to do".
$AlreadyCodes = @(-1978335189, -1978335135)           # 0x8A15002B UPDATE_NOT_APPLICABLE, 0x8A150061 PACKAGE_ALREADY_INSTALLED
$RebootCodes  = @(3010, 1641, -1978334967, -1978334966) # MSI reboot required/initiated, 0x8A150109/0x8A15010A reboot required

function Install-Pkg {
    param([string]$Id, [string]$Override, [string]$Scope)
    # Exit code 0 = installed (column output can truncate long IDs, so don't parse it).
    winget list --id $Id --exact --accept-source-agreements --disable-interactivity *> $null
    if ($LASTEXITCODE -eq 0) { Set-Result $Id 'already'; return }

    $wgArgs = @('install', '--id', $Id, '--exact', '--source', 'winget',
                '--accept-package-agreements', '--accept-source-agreements',
                '--disable-interactivity')
    if ($Override) { $wgArgs += @('--override', $Override) } else { $wgArgs += '--silent' }
    if ($Scope)    { $wgArgs += @('--scope', $Scope) }

    Write-Host "Installing $Id ..."
    & winget @wgArgs
    $code = $LASTEXITCODE
    if ($code -eq 0)                  { Set-Result $Id 'ok' }
    elseif ($AlreadyCodes -contains $code) { Set-Result $Id 'already' "exit $code" }
    elseif ($RebootCodes -contains $code)  { $script:RebootNeeded = $true; Set-Result $Id 'ok (reboot)' "exit $code" }
    else                              { Set-Result $Id 'FAILED' "exit $code" }
    Update-SessionPath
}

# ---------------------------------------------------------------- packages
Write-Step 'System tools'
Install-Pkg 'Microsoft.PowerToys'
Install-Pkg 'Microsoft.PowerShell'
Install-Pkg 'Microsoft.WindowsTerminal'
Install-Pkg 'voidtools.Everything'
Install-Pkg '7zip.7zip'

Write-Step 'Git, GitHub, editors, Claude'
Install-Pkg 'Git.Git'
Install-Pkg 'GitHub.cli'
Install-Pkg 'Microsoft.VisualStudioCode' -Scope 'machine'
# Claude Code, pnpm, Bun, uv, ripgrep, fd, jq, Sysinternals: per-user packages -> user-tools.ps1 (run non-admin).

Write-Step 'C++ build tools (MSVC + Windows SDK) - large download'
Install-Pkg 'Microsoft.VisualStudio.BuildTools' -Override '--wait --quiet --norestart --nocache --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'

Write-Step 'Languages and runtimes'
Install-Pkg 'OpenJS.NodeJS.LTS'
# System-wide install with PATH so it wins over the Microsoft Store "python" stub.
Install-Pkg 'Python.Python.3.14' -Override '/quiet InstallAllUsers=1 PrependPath=1 Include_launcher=1 Include_test=0'
Install-Pkg 'Rustlang.Rustup'
Install-Pkg 'GoLang.Go'
Install-Pkg 'Microsoft.DotNet.SDK.10'

Write-Step 'CLI tools'
Install-Pkg 'junegunn.fzf'

Write-Step 'Browsers (Edge is built in)'
Install-Pkg 'Google.Chrome'
Install-Pkg 'Mozilla.Firefox'

if ($WithDocker) { Write-Step 'Docker'; Install-Pkg 'Docker.DockerDesktop' } else { Set-Result 'Docker.DockerDesktop' 'skipped' 'pass -WithDocker' }
if ($WithSwift)  { Write-Step 'Swift';  Install-Pkg 'Swift.Toolchain' }      else { Set-Result 'Swift.Toolchain' 'skipped' 'pass -WithSwift' }

Update-SessionPath

# ---------------------------------------------------------------- post-install
Write-Step 'Rust toolchain'
if (Get-Command rustup -ErrorAction SilentlyContinue) {
    rustup default stable-x86_64-pc-windows-msvc 2>&1 | Out-Host
    if ($LASTEXITCODE -eq 0) { Set-Result 'rust-stable-msvc' 'ok' } else { Set-Result 'rust-stable-msvc' 'FAILED' "exit $LASTEXITCODE" }
} else { Set-Result 'rust-stable-msvc' 'FAILED' 'rustup not on PATH' }

# ---------------------------------------------------------------- settings
Write-Step 'Windows settings'
function Set-Reg([string]$path, [string]$name, $value, [string]$label) {
    try {
        if (-not (Test-Path $path)) { New-Item -Path $path -Force | Out-Null }
        New-ItemProperty -Path $path -Name $name -Value $value -PropertyType DWord -Force | Out-Null
        Set-Result $label 'ok'
    } catch { Set-Result $label 'FAILED' $_.Exception.Message }
}
Set-Reg 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock' 'AllowDevelopmentWithoutDevLicense' 1 'Developer Mode'
Set-Reg 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' 'LongPathsEnabled' 1 'Long paths'
Set-Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' 'HideFileExt' 0 'Show file extensions'
Set-Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' 'Hidden' 1 'Show hidden files'

if (Get-Command sudo -ErrorAction SilentlyContinue) {
    sudo config --enable normal 2>&1 | Out-Host
    if ($LASTEXITCODE -eq 0) { Set-Result 'sudo (inline)' 'ok' } else { Set-Result 'sudo (inline)' 'FAILED' "exit $LASTEXITCODE" }
} else { Set-Result 'sudo (inline)' 'skipped' 'sudo.exe not present on this build' }

Write-Step 'WSL'
wsl --status 2>&1 | Out-Null
if ($LASTEXITCODE -eq 0 -and (wsl -l -q 2>$null | Where-Object { $_ -match '\S' })) {
    Set-Result 'WSL' 'already'
} else {
    wsl --install -d Ubuntu --no-launch 2>&1 | Out-Host
    if ($LASTEXITCODE -eq 0) { $script:RebootNeeded = $true; Set-Result 'WSL' 'ok (reboot)' 'Ubuntu installed; run "wsl" after reboot to create your Linux user' }
    else { Set-Result 'WSL' 'FAILED' "exit $LASTEXITCODE" }
}

Write-Step 'Windows Sandbox'
$sandbox = Get-WindowsOptionalFeature -Online -FeatureName 'Containers-DisposableClientVM' -ErrorAction SilentlyContinue
if ($null -eq $sandbox) {
    Set-Result 'Windows Sandbox' 'skipped' 'not available on Windows 11 Home'
} elseif ($sandbox.State -eq 'Enabled') {
    Set-Result 'Windows Sandbox' 'already'
} else {
    try { Enable-WindowsOptionalFeature -Online -FeatureName 'Containers-DisposableClientVM' -All -NoRestart -ErrorAction Stop | Out-Null
          $script:RebootNeeded = $true; Set-Result 'Windows Sandbox' 'ok (reboot)' }
    catch { Set-Result 'Windows Sandbox' 'FAILED' $_.Exception.Message }
}

if ($DefenderExclusion) {
    Write-Step 'Defender exclusion'
    try { Add-MpPreference -ExclusionPath $DevRoot -ErrorAction Stop; Set-Result "Defender exclusion $DevRoot" 'ok' }
    catch { Set-Result "Defender exclusion $DevRoot" 'FAILED' $_.Exception.Message }
} else {
    Set-Result "Defender exclusion $DevRoot" 'skipped' 'pass -DefenderExclusion'
}

Write-Step 'Git defaults'
if (Get-Command git -ErrorAction SilentlyContinue) {
    git config --global core.autocrlf input      # keep LF from the Mac repos; never write CRLF into commits
    git config --global core.longpaths true
    git config --global init.defaultBranch main
    git config --global credential.helper manager
    Set-Result 'git config' 'ok' 'autocrlf=input, longpaths, defaultBranch=main, credential manager'
} else { Set-Result 'git config' 'FAILED' 'git not on PATH' }

# ---------------------------------------------------------------- summary
Write-Status
$failed = @($Results.Keys | Where-Object { $Results[$_].status -eq 'FAILED' })
Write-Step 'Done'
if ($failed.Count) { Write-Host "Failed: $($failed -join ', ')" -ForegroundColor Red } else { Write-Host 'Everything succeeded.' -ForegroundColor Green }
if ($script:RebootNeeded) { Write-Host 'Reboot needed to finish (WSL / features).' -ForegroundColor Yellow }
Write-Host "Summary: $StatusPath"
Stop-Transcript | Out-Null

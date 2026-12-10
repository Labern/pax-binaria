#Requires -Version 5.1
<#
.SYNOPSIS
  Second pass after setup.ps1: fonts, extra CLI/build tools, VS Code + Windows Terminal +
  PowerShell profile config, retry of anything setup.ps1 failed, and removal of the C:\dev
  Defender exclusion (the Dev Drive replaces it). Waits for setup.ps1 to finish first.
  Safe to re-run. Log: C:\dev\extras-log.txt   Summary: C:\dev\extras-status.json
#>
[CmdletBinding()] param()
$ErrorActionPreference = 'Continue'

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Host 'Requesting administrator rights (approve the UAC prompt)...' -ForegroundColor Yellow
    Start-Process powershell.exe -Verb RunAs -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$PSCommandPath`"")
    Write-Host 'Extras are running in a new administrator window. Log: C:\dev\extras-log.txt'
    exit 0
}

Start-Transcript -Path 'C:\dev\extras-log.txt' -Append | Out-Null
$Results = [ordered]@{}
function Write-Step([string]$m) { Write-Host "`n=== $m ===" -ForegroundColor Cyan }
function Set-Result([string]$n, [string]$s, [string]$d = '') {
    $Results[$n] = [ordered]@{ status = $s; detail = $d }
    Write-Host ("[{0}] {1} {2}" -f $s, $n, $d) -ForegroundColor $(if ($s -like 'FAILED*') { 'Red' } else { 'Green' })
}
function Update-SessionPath { $env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User') }

# ---------------------------------------------------------------- wait for setup.ps1
Write-Step 'Waiting for setup.ps1 to finish'
while (-not (Test-Path 'C:\dev\setup-status.json')) { Start-Sleep -Seconds 15 }
Write-Host 'setup.ps1 finished.'
Update-SessionPath

$AlreadyCodes = @(-1978335189, -1978335135)
$RebootCodes  = @(3010, 1641, -1978334967, -1978334966)
function Install-Pkg {
    param([string]$Id, [string]$Scope)
    winget list --id $Id --exact --accept-source-agreements --disable-interactivity *> $null
    if ($LASTEXITCODE -eq 0) { Set-Result $Id 'already'; return }
    $a = @('install','--id',$Id,'--exact','--source','winget','--silent',
           '--accept-package-agreements','--accept-source-agreements','--disable-interactivity')
    if ($Scope) { $a += @('--scope', $Scope) }
    Write-Host "Installing $Id ..."
    & winget @a
    $c = $LASTEXITCODE
    if ($c -eq 0 -or $AlreadyCodes -contains $c) { Set-Result $Id 'ok' }
    elseif ($RebootCodes -contains $c) { Set-Result $Id 'ok (reboot)' }
    else { Set-Result $Id 'FAILED' "exit $c" }
    Update-SessionPath
}

# ---------------------------------------------------------------- retry failures from setup.ps1
Write-Step 'Retry anything setup.ps1 failed'
$prev = Get-Content 'C:\dev\setup-status.json' -Raw | ConvertFrom-Json
foreach ($p in $prev.results.PSObject.Properties) {
    if ($p.Value.status -eq 'FAILED' -and $p.Name -match '^[\w-]+\.[\w.-]+$') { Install-Pkg $p.Name -Scope 'machine' }
}

# ---------------------------------------------------------------- packages
Write-Step 'C++ / build / packaging'
foreach ($id in 'Kitware.CMake','LLVM.LLVM','Microsoft.WinDbg','JRSoftware.InnoSetup') { Install-Pkg $id }
Write-Step 'Media (icons)'
Install-Pkg 'ImageMagick.ImageMagick'
# Per-user CLI tools (bat, eza, starship, ...) and Sysinternals live in user-tools.ps1:
# winget refuses user-scope portable installs from an admin window.

Write-Step 'WiX Toolset (MSI authoring, as a .NET tool)'
if (Get-Command dotnet -ErrorAction SilentlyContinue) {
    dotnet tool update --global wix 2>&1 | Out-Host
    if ($LASTEXITCODE -eq 0) { Set-Result 'wix (dotnet tool)' 'ok' } else { Set-Result 'wix (dotnet tool)' 'FAILED' "exit $LASTEXITCODE" }
} else { Set-Result 'wix (dotnet tool)' 'FAILED' 'dotnet not on PATH' }

# ---------------------------------------------------------------- fonts
Write-Step 'Fonts'
Install-Pkg 'DEVCOM.JetBrainsMonoNerdFont'

function Install-FontFiles([string[]]$files) {
    $reg = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts'
    foreach ($f in $files) {
        $name = [IO.Path]::GetFileName($f)
        $dest = Join-Path "$env:WINDIR\Fonts" $name
        if (-not (Test-Path $dest)) { Copy-Item $f $dest -Force }
        $face = [IO.Path]::GetFileNameWithoutExtension($f) + ' (TrueType)'
        New-ItemProperty -Path $reg -Name $face -Value $name -PropertyType String -Force | Out-Null
    }
}
$fontJobs = @(
    @{ Name = 'Inter';        Url = 'https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip';                     Pattern = '^InterVariable.*\.ttf$' },
    @{ Name = 'Cascadia Code'; Url = 'https://github.com/microsoft/cascadia-code/releases/download/v2407.24/CascadiaCode-2407.24.zip'; Pattern = '^Cascadia(Code|Mono)(Italic)?\.ttf$' }
)
foreach ($j in $fontJobs) {
    try {
        $work = Join-Path $env:TEMP ("font-" + [guid]::NewGuid())
        New-Item -ItemType Directory -Path $work | Out-Null
        $zip = Join-Path $work 'font.zip'
        Invoke-WebRequest -UseBasicParsing -Uri $j.Url -OutFile $zip
        Expand-Archive -Path $zip -DestinationPath (Join-Path $work 'x') -Force
        $files = Get-ChildItem (Join-Path $work 'x') -Recurse -File | Where-Object { $_.Name -match $j.Pattern } | ForEach-Object FullName
        if (-not $files) { throw "no files matched $($j.Pattern)" }
        Install-FontFiles $files
        Set-Result "font: $($j.Name)" 'ok' (($files | ForEach-Object { Split-Path $_ -Leaf }) -join ', ')
        Remove-Item $work -Recurse -Force
    } catch { Set-Result "font: $($j.Name)" 'FAILED' $_.Exception.Message }
}

# ---------------------------------------------------------------- VS Code
Write-Step 'VS Code settings + extensions'
$codeCmd = 'C:\Program Files\Microsoft VS Code\bin\code.cmd'
if (-not (Test-Path $codeCmd)) { $codeCmd = "$env:LOCALAPPDATA\Programs\Microsoft VS Code\bin\code.cmd" }
$vsDir  = Join-Path $env:APPDATA 'Code\User'
$vsFile = Join-Path $vsDir 'settings.json'
$want = [ordered]@{
    'editor.fontFamily'                        = "'JetBrainsMono Nerd Font', 'Cascadia Code', Consolas, monospace"
    'editor.fontLigatures'                     = $true
    'editor.fontSize'                          = 14
    'editor.lineHeight'                        = 1.5
    'terminal.integrated.fontFamily'           = "'JetBrainsMono Nerd Font'"
    'terminal.integrated.defaultProfile.windows' = 'PowerShell'
    'files.eol'                                = "`n"
    'git.autofetch'                            = $true
}
try {
    New-Item -ItemType Directory -Force -Path $vsDir | Out-Null
    $obj = New-Object PSObject
    if (Test-Path $vsFile) {
        $raw = Get-Content $vsFile -Raw
        if ($raw -and $raw.Trim()) {
            Copy-Item $vsFile "$vsFile.bak" -Force
            $obj = (($raw -split "`n") | Where-Object { $_ -notmatch '^\s*//' }) -join "`n" | ConvertFrom-Json
        }
    }
    foreach ($k in $want.Keys) { $obj | Add-Member -NotePropertyName $k -NotePropertyValue $want[$k] -Force }
    $obj | ConvertTo-Json -Depth 20 | Set-Content $vsFile -Encoding UTF8
    Set-Result 'VS Code settings' 'ok'
} catch { Set-Result 'VS Code settings' 'FAILED' $_.Exception.Message }

if (Test-Path $codeCmd) {
    $exts = 'anthropic.claude-code','ms-vscode.cpptools-extension-pack','rust-lang.rust-analyzer','ms-python.python',
            'charliermarsh.ruff','dbaeumer.vscode-eslint','esbenp.prettier-vscode','ms-dotnettools.csdevkit','golang.go',
            'swiftlang.swift-vscode','ms-vscode-remote.remote-wsl','ms-azuretools.vscode-docker','EditorConfig.EditorConfig',
            'usernamehw.errorlens','eamodio.gitlens'
    foreach ($e in $exts) {
        & $codeCmd --install-extension $e --force 2>&1 | Out-Null
        if ($LASTEXITCODE -eq 0) { Set-Result "vscode: $e" 'ok' } else { Set-Result "vscode: $e" 'FAILED' "exit $LASTEXITCODE" }
    }
} else { Set-Result 'VS Code extensions' 'FAILED' 'code.cmd not found' }

# ---------------------------------------------------------------- Windows Terminal
Write-Step 'Windows Terminal: font + PowerShell 7 default'
$wtFile = Join-Path $env:LOCALAPPDATA 'Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json'
try {
    if (Test-Path $wtFile) {
        Copy-Item $wtFile "$wtFile.bak" -Force
        $wt = ((Get-Content $wtFile -Raw) -split "`n" | Where-Object { $_ -notmatch '^\s*//' }) -join "`n" | ConvertFrom-Json
    } else {
        New-Item -ItemType Directory -Force -Path (Split-Path $wtFile) | Out-Null
        $wt = New-Object PSObject
    }
    $wt | Add-Member -NotePropertyName defaultProfile -NotePropertyValue '{574e775e-4f2a-5b96-ac1e-a2962a402336}' -Force  # PowerShell 7
    if (-not $wt.profiles) { $wt | Add-Member -NotePropertyName profiles -NotePropertyValue (New-Object PSObject) -Force }
    if ($wt.profiles -is [array]) { $wt.profiles = [pscustomobject]@{ list = $wt.profiles } }
    if (-not $wt.profiles.defaults) { $wt.profiles | Add-Member -NotePropertyName defaults -NotePropertyValue (New-Object PSObject) -Force }
    $wt.profiles.defaults | Add-Member -NotePropertyName font -NotePropertyValue ([pscustomobject]@{ face = 'JetBrainsMono Nerd Font'; size = 11 }) -Force
    $wt.profiles.defaults | Add-Member -NotePropertyName padding -NotePropertyValue '10' -Force
    $wt | ConvertTo-Json -Depth 30 | Set-Content $wtFile -Encoding UTF8
    Set-Result 'Windows Terminal settings' 'ok'
} catch { Set-Result 'Windows Terminal settings' 'FAILED' $_.Exception.Message }

# ---------------------------------------------------------------- PowerShell 7 profile
Write-Step 'PowerShell 7 profile (starship prompt, zoxide, predictions)'
try {
    $docs = [Environment]::GetFolderPath('MyDocuments')
    $prof = Join-Path $docs 'PowerShell\Microsoft.PowerShell_profile.ps1'
    New-Item -ItemType Directory -Force -Path (Split-Path $prof) | Out-Null
    $marker = '# >>> windows-setup extras >>>'
    $block = @'
# >>> windows-setup extras >>>
if (Get-Command starship -ErrorAction SilentlyContinue) { Invoke-Expression (& starship init powershell) }
if (Get-Command zoxide -ErrorAction SilentlyContinue)   { Invoke-Expression (& { (zoxide init powershell | Out-String) }) }
Set-PSReadLineOption -PredictionSource History -PredictionViewStyle ListView -ErrorAction SilentlyContinue
if (Get-Command eza -ErrorAction SilentlyContinue) { function ll { eza -la --git --icons @args } }
# <<< windows-setup extras <<<
'@
    if (-not ((Test-Path $prof) -and (Select-String -Path $prof -SimpleMatch $marker -Quiet))) { Add-Content -Path $prof -Value "`n$block" -Encoding UTF8 }
    Set-Result 'pwsh profile' 'ok' $prof
} catch { Set-Result 'pwsh profile' 'FAILED' $_.Exception.Message }

# ---------------------------------------------------------------- git + delta
if (Get-Command git -ErrorAction SilentlyContinue) {
    git config --global core.pager delta
    git config --global interactive.diffFilter 'delta --color-only'
    git config --global delta.navigate true
    git config --global merge.conflictStyle zdiff3
    Set-Result 'git delta pager' 'ok'
}

# ---------------------------------------------------------------- Defender: Dev Drive replaces the exclusion
Write-Step 'Defender'
try {
    if ((Get-MpPreference).ExclusionPath -contains 'C:\dev') { Remove-MpPreference -ExclusionPath 'C:\dev'; Set-Result 'Defender C:\dev exclusion' 'removed' }
    else { Set-Result 'Defender C:\dev exclusion' 'none' }
} catch { Set-Result 'Defender C:\dev exclusion' 'FAILED' $_.Exception.Message }

[ordered]@{ finished = (Get-Date).ToString('s'); results = $Results } | ConvertTo-Json -Depth 5 | Set-Content 'C:\dev\extras-status.json' -Encoding UTF8
$failed = @($Results.Keys | Where-Object { $Results[$_].status -like 'FAILED*' })
Write-Step 'Done'
if ($failed.Count) { Write-Host "Failed: $($failed -join ', ')" -ForegroundColor Red } else { Write-Host 'Everything succeeded.' -ForegroundColor Green }
Stop-Transcript | Out-Null

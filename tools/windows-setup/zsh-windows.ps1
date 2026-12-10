#Requires -Version 5.1
<#
.SYNOPSIS
  Native zsh on Windows via MSYS2 (UCRT64), sharing the Windows PATH so cl/cargo/node/gh work,
  with HOME = your Windows profile, starship prompt, autosuggestions, syntax highlighting,
  and a "zsh" profile in Windows Terminal. Run in a normal window; safe to re-run.
  Log: C:\dev\zsh-windows-log.txt
#>
$ErrorActionPreference = 'Stop'
Start-Transcript -Path 'C:\dev\zsh-windows-log.txt' -Append | Out-Null
try {
    $msys = 'C:\msys64'
    if (-not (Test-Path "$msys\usr\bin\bash.exe")) {
        winget install --id MSYS2.MSYS2 --exact --source winget --silent --accept-package-agreements --accept-source-agreements --disable-interactivity
        if (-not (Test-Path "$msys\usr\bin\bash.exe")) { throw "MSYS2 install failed (exit $LASTEXITCODE)" }
    }
    $bash = "$msys\usr\bin\bash.exe"

    # HOME = C:\Users\<you> (so ~ is the same folder as in PowerShell).
    $ns = "$msys\etc\nsswitch.conf"
    (Get-Content $ns) -replace '^db_home:.*$', 'db_home: windows' | Set-Content $ns -Encoding ASCII

    # Update twice (first pass may only update the core), then install zsh + git (for plugins).
    & $bash -lc 'pacman -Syu --noconfirm' | Out-Host
    & $bash -lc 'pacman -Syu --noconfirm' | Out-Host
    & $bash -lc 'pacman -S --noconfirm --needed zsh git' | Out-Host

    # Plugins (cloned into ~/.zsh).
    & $bash -lc 'mkdir -p ~/.zsh && cd ~/.zsh && { [ -d zsh-autosuggestions ] || git clone --depth 1 https://github.com/zsh-users/zsh-autosuggestions; } && { [ -d zsh-syntax-highlighting ] || git clone --depth 1 https://github.com/zsh-users/zsh-syntax-highlighting; }' | Out-Host

    # ~/.zshrc (Windows starship/zoxide/eza/bat are on the inherited PATH).
    $zshrc = Join-Path $env:USERPROFILE '.zshrc'
    $marker = '# >>> windows-setup >>>'
    if (-not ((Test-Path $zshrc) -and (Select-String -Path $zshrc -SimpleMatch $marker -Quiet))) {
        $block = @'
# >>> windows-setup >>>
HISTFILE=~/.zsh_history HISTSIZE=50000 SAVEHIST=50000
setopt share_history hist_ignore_dups auto_cd
autoload -Uz compinit && compinit -u
source ~/.zsh/zsh-autosuggestions/zsh-autosuggestions.zsh
source ~/.zsh/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh
command -v zoxide.exe >/dev/null && eval "$(zoxide init zsh)"
command -v starship.exe >/dev/null && eval "$(starship init zsh)"
command -v eza.exe >/dev/null && alias ls='eza' ll='eza -la --git --icons'
command -v bat.exe >/dev/null && alias cat='bat --paging=never'
alias open='start'
# <<< windows-setup <<<
'@
        [IO.File]::AppendAllText($zshrc, "`n" + ($block -replace "`r`n", "`n"), (New-Object Text.UTF8Encoding $false))
    }

    # Windows Terminal profile via a fragment (does not touch settings.json).
    $fragDir = Join-Path $env:LOCALAPPDATA 'Microsoft\Windows Terminal\Fragments\windows-setup'
    New-Item -ItemType Directory -Force -Path $fragDir | Out-Null
    $frag = @{
        profiles = @(@{
            guid              = '{6d1a3f1e-2b9c-4c5e-9a57-1f0c7e6a2d41}'
            name              = 'zsh'
            commandline       = 'C:\msys64\msys2_shell.cmd -defterm -here -no-start -ucrt64 -use-full-path -shell zsh'
            icon              = 'C:\msys64\ucrt64.ico'
            startingDirectory = 'D:\src'
            font              = @{ face = 'JetBrainsMono Nerd Font' }
        })
    }
    $frag | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $fragDir 'zsh.json') -Encoding UTF8

    'ZSH OK' | Set-Content 'C:\dev\zsh-windows-status.txt'
    Write-Host "`nzsh ready: open Windows Terminal, choose 'zsh' from the dropdown." -ForegroundColor Green
} catch {
    "ZSH FAILED: $($_.Exception.Message)" | Set-Content 'C:\dev\zsh-windows-status.txt'
    Write-Host "FAILED: $($_.Exception.Message)" -ForegroundColor Red
} finally { Stop-Transcript | Out-Null }

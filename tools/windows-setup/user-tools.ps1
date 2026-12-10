#Requires -Version 5.1
<#
.SYNOPSIS
  Per-user ("portable") CLI tools. Run in a NORMAL (non-admin) window: winget refuses to
  install user-scope portable packages from an admin context. Safe to re-run.
  Log: C:\dev\user-tools-log.txt
#>
Start-Transcript -Path 'C:\dev\user-tools-log.txt' -Append | Out-Null
$ids = 'pnpm.pnpm','Oven-sh.Bun','astral-sh.uv','BurntSushi.ripgrep.MSVC','sharkdp.fd','jqlang.jq',
       'sharkdp.bat','eza-community.eza','ajeetdsouza.zoxide','Starship.Starship','dandavison.delta',
       'JesseDuffield.lazygit','MikeFarah.yq','sharkdp.hyperfine','aristocratos.btop4win','Casey.Just',
       'tldr-pages.tlrc','Microsoft.Edit','Anthropic.ClaudeCode','Ninja-build.Ninja','Microsoft.NuGet','Gyan.FFmpeg'
$fail = @()
foreach ($id in $ids) {
    winget list --id $id --exact --accept-source-agreements --disable-interactivity *> $null
    if ($LASTEXITCODE -eq 0) { Write-Host "[already] $id"; continue }
    winget install --id $id --exact --source winget --silent --accept-package-agreements --accept-source-agreements --disable-interactivity
    if ($LASTEXITCODE -eq 0) { Write-Host "[ok] $id" -ForegroundColor Green } else { Write-Host "[FAILED] $id exit $LASTEXITCODE" -ForegroundColor Red; $fail += $id }
}
# Sysinternals: winget's copy fails a hash check (Microsoft updates the zip in place); the Store copy is the same suite.
winget list --id 9P7KNL5RWT25 --accept-source-agreements --disable-interactivity *> $null
if ($LASTEXITCODE -ne 0) {
    winget install --id 9P7KNL5RWT25 --source msstore --accept-package-agreements --accept-source-agreements --disable-interactivity
    if ($LASTEXITCODE -eq 0) { Write-Host '[ok] Sysinternals (Store)' -ForegroundColor Green } else { Write-Host "[FAILED] Sysinternals (Store) exit $LASTEXITCODE" -ForegroundColor Red; $fail += 'Sysinternals' }
} else { Write-Host '[already] Sysinternals (Store)' }
$summary = if ($fail) { "USER-TOOLS FAILED: $($fail -join ', ')" } else { 'USER-TOOLS OK' }
$summary | Tee-Object -FilePath 'C:\dev\user-tools-status.txt'
Stop-Transcript | Out-Null

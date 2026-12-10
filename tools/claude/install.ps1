# Puts Pax Binaria's memory (docs/MEMORY.md) into ~/.claude/CLAUDE.md and
# installs the /pax-binaria skill, so every Claude Code session on this machine
# has them and "Pick up Pax Binaria" works. Safe to re-run: it replaces only its
# own block (between the markers) and keeps everything else in the file.
$ErrorActionPreference = 'Stop'
$raw  = 'https://raw.githubusercontent.com/Labern/pax-binaria/main'
$dir  = Join-Path $HOME '.claude'; $file = Join-Path $dir 'CLAUDE.md'
$start = '<!-- pax-binaria:memory:start (managed by pax-binaria/tools/claude/install.ps1; edit docs/MEMORY.md in the repo instead) -->'
$end   = '<!-- pax-binaria:memory:end -->'
$utf8 = New-Object Text.UTF8Encoding $false
function Get-Text([string]$url) {
  $c = (Invoke-WebRequest -UseBasicParsing $url).Content
  if ($c -is [byte[]]) { $c = [Text.Encoding]::UTF8.GetString($c) }
  $c
}
$skillDir = Join-Path $dir 'skills\pax-binaria'
New-Item -ItemType Directory -Force $skillDir | Out-Null
[IO.File]::WriteAllText((Join-Path $skillDir 'SKILL.md'), (Get-Text "$raw/.claude/skills/pax-binaria/SKILL.md"), $utf8)
$memory = Get-Text "$raw/docs/MEMORY.md"
$other = ''
if (Test-Path $file) {
  Copy-Item $file "$file.bak" -Force
  $text = [IO.File]::ReadAllText($file, [Text.Encoding]::UTF8)
  # Drops this installer's block, and the older porting-lessons block it replaces.
  $other = [regex]::Replace($text, '(?s)<!-- pax-binaria:(memory|porting-lessons):start.*?<!-- pax-binaria:(memory|porting-lessons):end -->\r?\n?', '').Trim()
}
$out = ($(if ($other) { "$other`n`n" } else { '' })) + "$start`n$($memory.Trim())`n$end`n"
[IO.File]::WriteAllText($file, $out, $utf8)
Write-Output "Updated $file (previous copy in CLAUDE.md.bak) and the /pax-binaria skill"

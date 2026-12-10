# Puts Pax Binaria's porting lessons into ~/.claude/CLAUDE.md, so every Claude
# Code session on this machine has them. Safe to re-run: it replaces only its
# own block (between the markers) and keeps everything else in the file.
$ErrorActionPreference = 'Stop'
$url  = 'https://raw.githubusercontent.com/Labern/pax-binaria/main/docs/porting-lessons.md'
$dir  = Join-Path $HOME '.claude'; $file = Join-Path $dir 'CLAUDE.md'
$start = '<!-- pax-binaria:porting-lessons:start (managed by pax-binaria/tools/claude/install.ps1; edit docs/porting-lessons.md in the repo instead) -->'
$end   = '<!-- pax-binaria:porting-lessons:end -->'
New-Item -ItemType Directory -Force $dir | Out-Null
$lessons = (Invoke-WebRequest -UseBasicParsing $url).Content
if ($lessons -is [byte[]]) { $lessons = [Text.Encoding]::UTF8.GetString($lessons) }
$other = ''
if (Test-Path $file) {
  Copy-Item $file "$file.bak" -Force
  $text = [IO.File]::ReadAllText($file, [Text.Encoding]::UTF8)
  $other = [regex]::Replace($text, '(?s)<!-- pax-binaria:porting-lessons:start.*?<!-- pax-binaria:porting-lessons:end -->\r?\n?', '').Trim()
}
$out = ($(if ($other) { "$other`n`n" } else { '' })) + "$start`n$($lessons.Trim())`n$end`n"
[IO.File]::WriteAllText($file, $out, (New-Object Text.UTF8Encoding $false))
Write-Output "Updated $file (previous copy in CLAUDE.md.bak)"

#Requires -Version 5.1
<#
.SYNOPSIS
  Keep MacType OFF for the apps under test, so they render exactly as users will see them.
  Edits the [UnloadDll] list in MacType.ini (a marked block, safe to re-run), then opens MacWiz
  to switch MacType on. To exclude more apps later: add exe names to $TestApps and re-run.
#>
param([string[]]$TestApps = @())   # e.g. 'Usage.exe','Focus.exe'

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    $a = @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$PSCommandPath`"")
    if ($TestApps.Count) { $a += '-TestApps'; $a += ($TestApps -join ',') }
    Start-Process powershell.exe -Verb RunAs -ArgumentList $a
    exit 0
}

$ini = 'C:\Program Files\MacType\MacType.ini'
$begin = '; >>> Windows ports under test (render without MacType) >>>'
$end   = '; <<< Windows ports under test <<<'

$lines = [System.Collections.Generic.List[string]](Get-Content $ini)
# Drop any previous block.
$b = $lines.IndexOf($begin); $e = $lines.IndexOf($end)
if ($b -ge 0 -and $e -gt $b) { $lines.RemoveRange($b, $e - $b + 1) }

$block = @($begin) + ($TestApps | Sort-Object -Unique) + @($end)
$u = $lines.IndexOf('[UnloadDll]')
if ($u -lt 0) { $lines.Add(''); $lines.Add('[UnloadDll]'); $u = $lines.Count - 1 }
$lines.InsertRange($u + 1, [string[]]$block)
Set-Content -Path $ini -Value $lines -Encoding Unicode -ErrorAction Stop
'MACTYPE INI OK: ' + ($(if ($TestApps.Count) { $TestApps -join ', ' } else { '(no test apps yet)' })) | Set-Content 'C:\dev\mactype-status.txt'

Start-Process 'C:\Program Files\MacType\MacWiz.exe'

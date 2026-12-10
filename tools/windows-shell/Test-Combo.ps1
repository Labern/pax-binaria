param([string]$Edge='bottom', [string]$Size='default', [switch]$AutoHide)
# Puts the taskbar in one layout, grabs the screen, presses Ctrl+E to open the app's popover, grabs again.
# It SENDS KEYSTROKES and restarts Explorer: run it only when nobody is using the PC.
$sp=$PSScriptRoot
$out=Join-Path $env:TEMP 'binaria-shots'; New-Item -ItemType Directory -Force $out | Out-Null
if ($AutoHide) { & "$sp\Set-TestTaskbar.ps1" -Edge $Edge -Size $Size -AutoHide } else { & "$sp\Set-TestTaskbar.ps1" -Edge $Edge -Size $Size }
Start-Sleep 4
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class KB { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
public static void CtrlE() { keybd_event(0x11,0,0,UIntPtr.Zero); keybd_event(0x45,0,0,UIntPtr.Zero); keybd_event(0x45,0,2,UIntPtr.Zero); keybd_event(0x11,0,2,UIntPtr.Zero); } }
"@ -ErrorAction SilentlyContinue
[KB]::SetProcessDPIAware() | Out-Null
function Save-Grab([string]$name) {
  $W=[Windows.Forms.Screen]::PrimaryScreen.Bounds.Width; $H=[Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
  $b=New-Object Drawing.Bitmap $W,$H; $g=[Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0,0,0,0,$b.Size)
  $s=New-Object Drawing.Bitmap ([int]($W/2)),([int]($H/2)); $h=[Drawing.Graphics]::FromImage($s); $h.InterpolationMode='HighQualityBicubic'; $h.DrawImage($b,0,0,[int]($W/2),[int]($H/2))
  $s.Save("$out\$name.png"); $g.Dispose(); $h.Dispose(); $b.Dispose(); $s.Dispose()
}
$tag="$Edge-$Size"
Save-Grab "$tag-strip"
$id=(Get-Process usage | ? { $_.Path -like 'D:\src\Labern\usage\windows*' }).Id
& "$sp\List-UsageWindows.ps1" -ProcId $id | Select -First 1
[KB]::CtrlE(); Start-Sleep 2
Save-Grab "$tag-popover"
& "$sp\List-UsageWindows.ps1" -ProcId $id | Select -Last 1
[KB]::CtrlE(); Start-Sleep 1
Get-Content "$env:APPDATA\ClaudeUsageMonitor\strip-debug.log" -Tail 2
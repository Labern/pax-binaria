param([ValidateSet('left','top','right','bottom')][string]$Edge='bottom', [ValidateSet('default','small')][string]$Size='default', [switch]$AutoHide)
# Test helper: put the taskbar on an edge, at a size, then restart Explorer.
$k='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3'
$s=(Get-ItemProperty $k).Settings
$s[12]=@{left=0;top=1;right=2;bottom=3}[$Edge]
$s[8]= if ($AutoHide) { 3 } else { 2 }
Set-ItemProperty $k -Name Settings -Value $s
$a='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
# size is set through Settings (Set-SmallIcons.ps1); the registry alone doesn't apply on 25H2
$me=(Get-Process -Id $PID).SessionId; Get-Process explorer | ? SessionId -eq $me | Stop-Process -Force
Start-Sleep 4
if (-not (Get-Process explorer -ErrorAction SilentlyContinue | ? SessionId -eq $me)) { Start-Process explorer.exe; Start-Sleep 4 }
Add-Type -Namespace T -Name AB -MemberDefinition @"
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
[StructLayout(LayoutKind.Sequential)] public struct APPBARDATA { public int cbSize; public System.IntPtr hWnd; public uint cb; public uint uEdge; public RECT rc; public System.IntPtr lParam; }
[DllImport("shell32.dll")] public static extern System.UIntPtr SHAppBarMessage(uint msg, ref APPBARDATA d);
"@ -ErrorAction SilentlyContinue
$d = New-Object T.AB+APPBARDATA; $d.cbSize=[Runtime.InteropServices.Marshal]::SizeOf($d)
[void][T.AB]::SHAppBarMessage(5, [ref]$d)
$edges='left','top','right','bottom'
"asked $Edge/$Size -> edge=$($edges[$d.uEdge]) rect=$($d.rc.L),$($d.rc.T),$($d.rc.R),$($d.rc.B) (DPI-unaware coords)"
#Requires -Version 5.1
<#
.SYNOPSIS
  Create a Dev Drive (ReFS, Defender performance mode) backed by a growable VHDX, mount it
  at every boot, point package caches at it, and drop the C:\dev Defender exclusion.
  Safe to re-run. Log: C:\dev\devdrive-log.txt
#>
[CmdletBinding()]
param(
    [string]$Letter   = 'D',
    [string]$VhdPath  = 'C:\DevDrive\DevDrive.vhdx',
    [int]   $SizeGB   = 256,
    [string]$Label    = 'DevDrive'
)
$ErrorActionPreference = 'Stop'

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Host 'Requesting administrator rights (approve the UAC prompt)...' -ForegroundColor Yellow
    Start-Process powershell.exe -Verb RunAs -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$PSCommandPath`"",'-Letter',$Letter,'-VhdPath',"`"$VhdPath`"",'-SizeGB',$SizeGB,'-Label',$Label)
    Write-Host 'Dev Drive setup is running in a new administrator window. Log: C:\dev\devdrive-log.txt'
    exit 0
}

Start-Transcript -Path 'C:\dev\devdrive-log.txt' -Append | Out-Null
try {
    $root = "${Letter}:\"

    # 1. VHDX + volume -------------------------------------------------------
    if (Test-Path $root) {
        Write-Host "$root already exists; skipping creation."
    } else {
        New-Item -ItemType Directory -Force -Path (Split-Path $VhdPath) | Out-Null
        if (-not (Test-Path $VhdPath)) {
            $maxMB = $SizeGB * 1024
            $dp = Join-Path $env:TEMP 'devdrive-create.txt'
            "create vdisk file=`"$VhdPath`" maximum=$maxMB type=expandable" | Set-Content $dp -Encoding ASCII
            diskpart /s $dp | Out-Host
            if (-not (Test-Path $VhdPath)) { throw 'diskpart did not create the VHDX' }
        }
        $img = Get-DiskImage -ImagePath $VhdPath
        if (-not $img.Attached) { $img = Mount-DiskImage -ImagePath $VhdPath -NoDriveLetter -PassThru }
        $disk = $img | Get-Disk
        if ($disk.PartitionStyle -eq 'RAW') { Initialize-Disk -Number $disk.Number -PartitionStyle GPT }
        $part = Get-Partition -DiskNumber $disk.Number -ErrorAction SilentlyContinue | Where-Object Type -eq 'Basic' | Select-Object -First 1
        if (-not $part) { $part = New-Partition -DiskNumber $disk.Number -UseMaximumSize }
        $part | Set-Partition -NewDriveLetter $Letter
        Format-Volume -DriveLetter $Letter -DevDrive -FileSystem ReFS -NewFileSystemLabel $Label -Confirm:$false -Force | Out-Host
    }

    # 2. Trust + performance mode -------------------------------------------
    fsutil devdrv trust "${Letter}:" | Out-Host
    fsutil devdrv query "${Letter}:" | Out-Host

    # 3. Mount at every boot ---------------------------------------------------
    $action  = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -Command `"if (-not (Get-DiskImage -ImagePath '$VhdPath').Attached) { Mount-DiskImage -ImagePath '$VhdPath' }`""
    $trigger = New-ScheduledTaskTrigger -AtStartup
    $princ   = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -RunLevel Highest
    Register-ScheduledTask -TaskName 'Mount Dev Drive' -Action $action -Trigger $trigger -Principal $princ -Force | Out-Null
    Write-Host "Scheduled task 'Mount Dev Drive' registered (mounts $VhdPath at boot)."

    # 4. Folders + package caches (user environment) --------------------------
    $pk = "${Letter}:\packages"
    $dirs = @("${Letter}:\src\Labern", $pk)
    $envs = [ordered]@{
        npm_config_cache       = "$pk\npm"
        NUGET_PACKAGES         = "$pk\nuget"
        PIP_CACHE_DIR          = "$pk\pip"
        UV_CACHE_DIR           = "$pk\uv"
        GOMODCACHE             = "$pk\go\mod"
        GOCACHE                = "$pk\go\build"
        BUN_INSTALL_CACHE_DIR  = "$pk\bun"
        VCPKG_DEFAULT_BINARY_CACHE = "$pk\vcpkg"
        GRADLE_USER_HOME       = "$pk\gradle"
    }
    foreach ($d in $dirs + @($envs.Values)) { New-Item -ItemType Directory -Force -Path $d | Out-Null }
    foreach ($k in $envs.Keys) {
        [Environment]::SetEnvironmentVariable($k, $envs[$k], 'User')
        Write-Host "set $k = $($envs[$k])"
    }
    # pnpm keeps its store on the same drive as the project automatically (D:\.pnpm-store).

    # 5. Defender: the Dev Drive replaces the blanket C:\dev exclusion ----------
    if ((Get-MpPreference).ExclusionPath -contains 'C:\dev') {
        Remove-MpPreference -ExclusionPath 'C:\dev'
        Write-Host 'Removed Defender exclusion for C:\dev (Dev Drive performance mode covers it).'
    }

    'DEVDRIVE OK' | Set-Content 'C:\dev\devdrive-status.txt'
    Write-Host "`nDev Drive ready at $root" -ForegroundColor Green
} catch {
    "DEVDRIVE FAILED: $($_.Exception.Message)" | Set-Content 'C:\dev\devdrive-status.txt'
    Write-Host "FAILED: $($_.Exception.Message)" -ForegroundColor Red
} finally {
    Stop-Transcript | Out-Null
}

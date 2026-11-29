#Requires -Version 5.1
<#
.SYNOPSIS
    Applies Administrator-level Windows scheduling & service optimizations for Valorant with full backup & rollback.
.DESCRIPTION
    Must be run from an elevated (Administrator) PowerShell session.
    1. Exports HKLM Multimedia\SystemProfile .reg backup and saves full Registry + Service snapshots into manifest.json.
    2. Tunes MMCSS (SystemResponsiveness=10, NetworkThrottlingIndex=0xFFFFFFFF, Tasks\Games Priority=6, Scheduling Category=High, SFIO Priority=High).
    3. Sets IFEO CpuPriorityClass=3 (High) for VALORANT-Win64-Shipping.exe (never touches Riot Vanguard vgc/vgk).
    4. Sets SysMain and WSearch services to Manual startup (unless -SkipServices is passed).
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [switch]$SkipServices,
    [string]$BackupRoot = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not $BackupRoot) {
    $BackupRoot = Join-Path $PSScriptRoot 'backups'
}

Import-Module -Name (Join-Path $PSScriptRoot 'lib\ValorantOptimizer.psm1') -Force

Write-Host '=== Valorant Max FPS Optimizer (Administrator-Level) ===' -ForegroundColor Cyan

# Hard guard: Require Administrator privileges before making any changes
if (-not (Test-IsAdministrator)) {
    Write-Host '[BLOCKED] Script này cần quyền Administrator để chỉnh sửa HKLM Registry và Windows Services.' -ForegroundColor Red
    Write-Host 'Cách chạy đúng:' -ForegroundColor Yellow
    Write-Host '  1. Mở Start -> gõ PowerShell -> chuột phải chọn "Run as administrator"' -ForegroundColor Yellow
    Write-Host '  2. Chạy lệnh: powershell -ExecutionPolicy Bypass -File "D:\VALB\apply-admin-optimizations.ps1"' -ForegroundColor Yellow
    exit 1
}

$sysProfilePath = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile'
$gamesTaskPath  = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games'
$ifeoPerfPath   = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\VALORANT-Win64-Shipping.exe\PerfOptions'

$targetServices = @('SysMain', 'WSearch')

# 1. Collect exact Registry & Service snapshots before making changes
$regSnapshots = @(
    (Get-RegistryValueSnapshot -Path $sysProfilePath -Name 'SystemResponsiveness'),
    (Get-RegistryValueSnapshot -Path $sysProfilePath -Name 'NetworkThrottlingIndex'),
    (Get-RegistryValueSnapshot -Path $gamesTaskPath  -Name 'GPU Priority'),
    (Get-RegistryValueSnapshot -Path $gamesTaskPath  -Name 'Priority'),
    (Get-RegistryValueSnapshot -Path $gamesTaskPath  -Name 'Scheduling Category'),
    (Get-RegistryValueSnapshot -Path $gamesTaskPath  -Name 'SFIO Priority'),
    (Get-RegistryValueSnapshot -Path $ifeoPerfPath   -Name 'CpuPriorityClass')
)

$serviceSnapshots = New-Object System.Collections.Generic.List[object]
if (-not $SkipServices) {
    foreach ($svcName in $targetServices) {
        Assert-SafeServiceName -ServiceName $svcName
        $svc = Get-Service -Name $svcName -ErrorAction SilentlyContinue
        if ($svc) {
            $cimSvc = Get-CimInstance -ClassName Win32_Service -Filter "Name='$svcName'" -ErrorAction SilentlyContinue
            $startMode = switch ($cimSvc.StartMode) {
                'Auto'     { 'Automatic' }
                'Manual'   { 'Manual' }
                'Disabled' { 'Disabled' }
                default    { $svc.StartType.ToString() }
            }
            $serviceSnapshots.Add([PSCustomObject]@{
                Name      = $svcName
                StartType = $startMode
                Status    = $svc.Status.ToString()
            }) | Out-Null
        }
    }
}

$timestamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$backupDir = Join-Path $BackupRoot "admin-$timestamp"

if ($PSCmdlet.ShouldProcess($backupDir, 'Tạo bản sao lưu HKLM Registry & trạng thái dịch vụ')) {
    $manifestPath = Backup-FileWithTimestamp `
        -FilePaths @() `
        -BackupDir $backupDir `
        -Scope 'admin' `
        -RegistrySnapshots $regSnapshots `
        -ServiceSnapshots @($serviceSnapshots.ToArray())

    # Additional raw .reg export for extra safety
    $regExportFile = Join-Path $backupDir 'Multimedia_SystemProfile.reg'
    & reg.exe export 'HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile' $regExportFile /y | Out-Null

    Write-Host "[BACKUP] Đã sao lưu Registry & Services tại: $manifestPath" -ForegroundColor Green

    # Best-effort Windows System Restore Point (ReviOS may have System Protection disabled)
    try {
        Checkpoint-Computer -Description "VALB Pre-Admin-Optimization $timestamp" -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop
        Write-Host '[BACKUP] Đã tạo System Restore Point.' -ForegroundColor Green
    } catch {
        Write-Host "[INFO] Bỏ qua System Restore Point (có thể System Protection đang tắt trên ReviOS): $($_.Exception.Message)" -ForegroundColor DarkGray
    }
}

# 2. Apply MMCSS Gaming Scheduler tweaks
if ($PSCmdlet.ShouldProcess($sysProfilePath, 'Tối ưu MMCSS SystemProfile (SystemResponsiveness=10, NetworkThrottlingIndex=0xFFFFFFFF)')) {
    $netThrottleDWord = Convert-UInt32ToRegistryDWord -Value 4294967295
    New-ItemProperty -LiteralPath $sysProfilePath -Name 'SystemResponsiveness' -Value 10 -PropertyType DWord -Force | Out-Null
    New-ItemProperty -LiteralPath $sysProfilePath -Name 'NetworkThrottlingIndex' -Value $netThrottleDWord -PropertyType DWord -Force | Out-Null
    Write-Host '[OK] Đã tối ưu Multimedia\SystemProfile (SystemResponsiveness=10, NetworkThrottlingIndex=0xFFFFFFFF).' -ForegroundColor Green
}

if ($PSCmdlet.ShouldProcess($gamesTaskPath, 'Tối ưu MMCSS Tasks\Games (GPU Priority=8, Priority=6, Scheduling Category=High, SFIO Priority=High)')) {
    New-ItemProperty -LiteralPath $gamesTaskPath -Name 'GPU Priority' -Value 8 -PropertyType DWord -Force | Out-Null
    New-ItemProperty -LiteralPath $gamesTaskPath -Name 'Priority' -Value 6 -PropertyType DWord -Force | Out-Null
    New-ItemProperty -LiteralPath $gamesTaskPath -Name 'Scheduling Category' -Value 'High' -PropertyType String -Force | Out-Null
    New-ItemProperty -LiteralPath $gamesTaskPath -Name 'SFIO Priority' -Value 'High' -PropertyType String -Force | Out-Null
    Write-Host '[OK] Đã tối ưu Multimedia\SystemProfile\Tasks\Games.' -ForegroundColor Green
}

# 3. Apply IFEO CPU Priority High (3) for VALORANT-Win64-Shipping.exe
if ($PSCmdlet.ShouldProcess($ifeoPerfPath, 'Đặt CPU Priority = High (CpuPriorityClass=3) cho VALORANT-Win64-Shipping.exe')) {
    if (-not (Test-Path -LiteralPath $ifeoPerfPath)) {
        New-Item -Path $ifeoPerfPath -Force | Out-Null
    }
    New-ItemProperty -LiteralPath $ifeoPerfPath -Name 'CpuPriorityClass' -Value 3 -PropertyType DWord -Force | Out-Null
    Write-Host '[OK] Đã đặt IFEO CpuPriorityClass = 3 (High) cho VALORANT-Win64-Shipping.exe.' -ForegroundColor Green
}

# 4. Set SysMain and WSearch to Manual (whitelisted only)
if (-not $SkipServices) {
    foreach ($svcName in $targetServices) {
        Assert-SafeServiceName -ServiceName $svcName
        $svc = Get-Service -Name $svcName -ErrorAction SilentlyContinue
        if ($svc) {
            if ($PSCmdlet.ShouldProcess($svcName, 'Chuyển dịch vụ sang Manual và tạm dừng')) {
                Set-Service -Name $svcName -StartupType Manual -ErrorAction Stop
                if ($svc.Status -eq 'Running') {
                    Stop-Service -Name $svcName -Force -ErrorAction SilentlyContinue
                }
                Write-Host "[OK] Đã chuyển dịch vụ [$svcName] sang Manual." -ForegroundColor Green
            }
        }
    }
}

Write-Host ''
Write-Host 'Hoàn tất tối ưu cấp Administrator! Khởi động lại máy để MMCSS và thay đổi dịch vụ có hiệu lực đầy đủ.' -ForegroundColor Cyan
Write-Host 'Để hoàn tác 100%, chạy PowerShell quyền Administrator: powershell -ExecutionPolicy Bypass -File "D:\VALB\revert-all.ps1"' -ForegroundColor Yellow
exit 0

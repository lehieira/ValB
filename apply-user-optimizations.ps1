#Requires -Version 5.1
<#
.SYNOPSIS
    Applies safe User-level Valorant FPS optimizations with automatic backup and full rollback support.
.DESCRIPTION
    1. Verifies VALORANT is not currently running (prevents config overwrite conflicts).
    2. Backs up active GameUserSettings.ini files and HKCU registry keys into D:\VALB\backups\user-<timestamp>\manifest.json.
    3. Optimizes [ScalabilityGroups] (Balanced Max FPS + Visibility: ViewDistance=1, others=0) while preserving resolution, monitor, and never touching RiotUserSettings.ini (crosshair/sens/keybinds).
    4. Enables Windows Game Mode (AutoGameModeEnabled=1, AllowAutoGameMode=1).
    5. Registers VALORANT-Win64-Shipping.exe as High Performance GPU (GpuPreference=2;).
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [switch]$LockReadOnly,
    [string]$BackupRoot = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not $BackupRoot) {
    $BackupRoot = Join-Path $PSScriptRoot 'backups'
}

Import-Module -Name (Join-Path $PSScriptRoot 'lib\ValorantOptimizer.psm1') -Force

Write-Host '=== Valorant Max FPS Optimizer (User-Level) ===' -ForegroundColor Cyan

# 1. Prevent editing while game is actively running
$runningGame = Get-Process -Name 'VALORANT-Win64-Shipping' -ErrorAction SilentlyContinue
if ($runningGame) {
    Write-Error 'VALORANT đang chạy! Vui lòng tắt game hoàn toàn trước khi áp dụng tối ưu để tránh game ghi đè lại file config.'
    exit 1
}

# 2. Discover Valorant configs and executable
$configPaths = @(Get-ActiveValorantConfigPaths)
if ($configPaths.Count -eq 0) {
    Write-Error 'Không tìm thấy file GameUserSettings.ini trong %LOCALAPPDATA%\VALORANT\Saved\Config.'
    exit 1
}

$valExe = Resolve-ValorantExePath
if (-not $valExe) {
    Write-Warning 'Không tìm thấy VALORANT-Win64-Shipping.exe tự động; sẽ bỏ qua mục DirectX GPU Preference.'
}

# 3. Snapshot existing HKCU Registry values
$gameBarPath = 'HKCU:\Software\Microsoft\GameBar'
$gpuPrefPath = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'

$regSnapshots = New-Object System.Collections.Generic.List[object]
$regSnapshots.Add((Get-RegistryValueSnapshot -Path $gameBarPath -Name 'AutoGameModeEnabled')) | Out-Null
$regSnapshots.Add((Get-RegistryValueSnapshot -Path $gameBarPath -Name 'AllowAutoGameMode')) | Out-Null
if ($valExe) {
    $regSnapshots.Add((Get-RegistryValueSnapshot -Path $gpuPrefPath -Name $valExe)) | Out-Null
}

$timestamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$backupDir = Join-Path $BackupRoot "user-$timestamp"

Write-Host "Phát hiện $($configPaths.Count) file GameUserSettings.ini:" -ForegroundColor Gray
foreach ($cp in $configPaths) { Write-Host "  - $cp" -ForegroundColor Gray }
if ($valExe) {
    Write-Host "Phát hiện Valorant Exe: $valExe" -ForegroundColor Gray
}

if ($PSCmdlet.ShouldProcess($backupDir, 'Tạo bản sao lưu cấu hình Valorant & HKCU Registry')) {
    $manifestPath = Backup-FileWithTimestamp `
        -FilePaths $configPaths `
        -BackupDir $backupDir `
        -Scope 'user' `
        -RegistrySnapshots @($regSnapshots.ToArray())
    Write-Host "[BACKUP] Đã lưu bản sao lưu tại: $manifestPath" -ForegroundColor Green
}

# 4. Optimize GameUserSettings.ini files
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
foreach ($cfgPath in $configPaths) {
    Assert-SafeConfigFile -Path $cfgPath
    if ($PSCmdlet.ShouldProcess($cfgPath, 'Cập nhật [ScalabilityGroups] tối ưu Max FPS (giữ nguyên độ phân giải & màn hình)')) {
        $fileItem = Get-Item -LiteralPath $cfgPath
        $wasReadOnly = $fileItem.IsReadOnly
        if ($wasReadOnly) { $fileItem.IsReadOnly = $false }

        $rawContent = [System.IO.File]::ReadAllText($cfgPath, $utf8NoBom)
        $optimizedContent = Optimize-GameUserSettingsContent -Content $rawContent
        [System.IO.File]::WriteAllText($cfgPath, $optimizedContent, $utf8NoBom)

        if ($LockReadOnly) {
            Set-ItemProperty -LiteralPath $cfgPath -Name IsReadOnly -Value $true
            Write-Host "[OK] Đã tối ưu và khóa Read-Only: $cfgPath" -ForegroundColor Green
        } else {
            Write-Host "[OK] Đã tối ưu: $cfgPath" -ForegroundColor Green
        }
    }
}

# 5. Enable Windows Game Mode
if ($PSCmdlet.ShouldProcess($gameBarPath, 'Bật Windows Game Mode (AutoGameModeEnabled=1, AllowAutoGameMode=1)')) {
    if (-not (Test-Path -LiteralPath $gameBarPath)) {
        New-Item -Path $gameBarPath -Force | Out-Null
    }
    New-ItemProperty -LiteralPath $gameBarPath -Name 'AutoGameModeEnabled' -Value 1 -PropertyType DWord -Force | Out-Null
    New-ItemProperty -LiteralPath $gameBarPath -Name 'AllowAutoGameMode' -Value 1 -PropertyType DWord -Force | Out-Null
    Write-Host '[OK] Đã bật Windows Game Mode (AutoGameModeEnabled = 1).' -ForegroundColor Green
}

# 6. Register VALORANT-Win64-Shipping.exe for High Performance GPU
if ($valExe) {
    if ($PSCmdlet.ShouldProcess("$gpuPrefPath\$valExe", 'Đặt DirectX GPU Preference = High Performance (GpuPreference=2;)')) {
        if (-not (Test-Path -LiteralPath $gpuPrefPath)) {
            New-Item -Path $gpuPrefPath -Force | Out-Null
        }
        New-ItemProperty -LiteralPath $gpuPrefPath -Name $valExe -Value 'GpuPreference=2;' -PropertyType String -Force | Out-Null
        Write-Host "[OK] Đã gán High Performance GPU cho: $valExe" -ForegroundColor Green
    }
}

Write-Host ''
Write-Host 'Hoàn tất tối ưu cấp User!' -ForegroundColor Cyan
Write-Host '  - Để hoàn tác 100%, chạy: powershell -ExecutionPolicy Bypass -File "D:\VALB\revert-all.ps1"' -ForegroundColor Yellow
Write-Host '  - Để áp dụng thêm tối ưu cấp Admin (MMCSS, CPU Priority High, SysMain/WSearch Manual), chạy PowerShell quyền Administrator và thực thi: D:\VALB\apply-admin-optimizations.ps1' -ForegroundColor Yellow
exit 0

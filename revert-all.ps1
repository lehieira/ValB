#Requires -Version 5.1
<#
.SYNOPSIS
    Reverts Valorant FPS optimizations cleanly using saved backup manifests.
.DESCRIPTION
    Restores the most recent User backup and (when run as Administrator) the most recent Admin backup,
    or a specific backup folder passed via -BackupDir.
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [string]$BackupDir = '',
    [string]$BackupRoot = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not $BackupRoot) {
    $BackupRoot = Join-Path $PSScriptRoot 'backups'
}

Import-Module -Name (Join-Path $PSScriptRoot 'lib\ValorantOptimizer.psm1') -Force

Write-Host '=== Valorant Max FPS Optimizer — Rollback / Restore ===' -ForegroundColor Cyan

$runningGame = Get-Process -Name 'VALORANT-Win64-Shipping' -ErrorAction SilentlyContinue
if ($runningGame) {
    Write-Error 'VALORANT đang chạy! Vui lòng tắt game trước khi khôi phục cấu hình.'
    exit 1
}

$manifestsToRestore = New-Object System.Collections.Generic.List[string]

if ($BackupDir) {
    $m = Join-Path $BackupDir 'manifest.json'
    if (-not (Test-Path -LiteralPath $m)) {
        Write-Error "Không tìm thấy manifest.json trong thư mục: $BackupDir"
        exit 1
    }
    $manifestsToRestore.Add($m) | Out-Null
} else {
    if (-not (Test-Path -LiteralPath $BackupRoot)) {
        Write-Warning "Chưa có thư mục backup nào tại: $BackupRoot"
        exit 0
    }

    $latestUser = Get-ChildItem -LiteralPath $BackupRoot -Directory -Filter 'user-*' -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($latestUser) {
        $um = Join-Path $latestUser.FullName 'manifest.json'
        if (Test-Path -LiteralPath $um) { $manifestsToRestore.Add($um) | Out-Null }
    }

    $latestAdmin = Get-ChildItem -LiteralPath $BackupRoot -Directory -Filter 'admin-*' -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($latestAdmin) {
        $am = Join-Path $latestAdmin.FullName 'manifest.json'
        if (Test-Path -LiteralPath $am) { $manifestsToRestore.Add($am) | Out-Null }
    }
}

if ($manifestsToRestore.Count -eq 0) {
    Write-Warning 'Không tìm thấy bản sao lưu (manifest.json) nào để khôi phục.'
    exit 0
}

$adminSkipped = $false
foreach ($manifestPath in $manifestsToRestore) {
    $meta = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    if ($meta.Scope -eq 'admin' -and (-not (Test-IsAdministrator))) {
        Write-Warning "Bỏ qua bản sao lưu cấp Admin ($manifestPath) vì phiên hiện tại không có quyền Administrator."
        Write-Host '  -> Để khôi phục phần Admin (MMCSS, IFEO, Services), hãy chạy lại revert-all.ps1 bằng PowerShell quyền Administrator.' -ForegroundColor Yellow
        $adminSkipped = $true
        continue
    }

    if ($PSCmdlet.ShouldProcess($manifestPath, "Khôi phục toàn bộ cấu hình (Scope: $($meta.Scope))")) {
        Restore-FromBackupManifest -ManifestPath $manifestPath
        Write-Host "[RESTORED] Đã khôi phục thành công từ: $manifestPath" -ForegroundColor Green
    }
}

if ($adminSkipped) {
    exit 2
}

Write-Host 'Hoàn tất khôi phục 100%!' -ForegroundColor Cyan
exit 0

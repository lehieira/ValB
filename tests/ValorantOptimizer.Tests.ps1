#Requires -Version 5.1
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$RepoRoot = Split-Path -Parent $PSScriptRoot
$ModulePath = Join-Path $RepoRoot 'lib\ValorantOptimizer.psm1'

$script:Passed = 0
$script:Failed = 0
$script:Failures = New-Object System.Collections.Generic.List[string]

function Invoke-TestCase {
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][scriptblock]$TestBlock
    )
    try {
        & $TestBlock
        $script:Passed++
        Write-Host "[PASS] $Name" -ForegroundColor Green
    } catch {
        $script:Failed++
        $msg = "[FAIL] $Name :: $($_.Exception.Message)"
        $script:Failures.Add($msg) | Out-Null
        Write-Host $msg -ForegroundColor Red
    }
}

function Assert-Equal {
    param($Expected, $Actual, [string]$Message = '')
    if ($Expected -cne $Actual) {
        throw "Assertion failed ($Message). Expected: [$Expected] | Actual: [$Actual]"
    }
}

function Assert-True {
    param([bool]$Condition, [string]$Message = 'Expected True')
    if (-not $Condition) {
        throw "Assertion failed: $Message"
    }
}

function Assert-Throws {
    param([scriptblock]$Block, [string]$ExpectedPattern = '')
    $threw = $false
    $errMsg = ''
    try {
        & $Block
    } catch {
        $threw = $true
        $errMsg = $_.Exception.Message
    }
    if (-not $threw) {
        throw "Expected exception was NOT thrown."
    }
    if ($ExpectedPattern -and ($errMsg -notmatch $ExpectedPattern)) {
        throw "Exception message [$errMsg] did not match expected pattern [$ExpectedPattern]."
    }
}

Write-Host "=== Running ValorantOptimizer Automated Test Suite ===" -ForegroundColor Cyan

# Test 1: Module exists and imports cleanly
Invoke-TestCase -Name 'Module lib\ValorantOptimizer.psm1 exists and imports' -TestBlock {
    Assert-True (Test-Path -LiteralPath $ModulePath) "Module not found at $ModulePath"
    Import-Module -Name $ModulePath -Force -ErrorAction Stop
    Assert-True ([bool](Get-Command -Name 'Optimize-GameUserSettingsContent' -ErrorAction SilentlyContinue)) 'Missing Optimize-GameUserSettingsContent'
    Assert-True ([bool](Get-Command -Name 'Backup-FileWithTimestamp' -ErrorAction SilentlyContinue)) 'Missing Backup-FileWithTimestamp'
    Assert-True ([bool](Get-Command -Name 'Restore-FromBackupManifest' -ErrorAction SilentlyContinue)) 'Missing Restore-FromBackupManifest'
    Assert-True ([bool](Get-Command -Name 'Assert-SafeServiceName' -ErrorAction SilentlyContinue)) 'Missing Assert-SafeServiceName'
    Assert-True ([bool](Get-Command -Name 'Assert-SafeConfigFile' -ErrorAction SilentlyContinue)) 'Missing Assert-SafeConfigFile'
}

if (Test-Path -LiteralPath $ModulePath) {
    Import-Module -Name $ModulePath -Force
}

# Test 2 (AC-01): Optimize ScalabilityGroups while preserving user settings 100%
Invoke-TestCase -Name 'AC-01: Optimize-GameUserSettingsContent sets Balanced Max FPS and preserves resolution/monitor' -TestBlock {
    $sampleIni = @(
        '[/Script/ShooterGame.ShooterGameUserSettings]'
        'DefaultMonitorDeviceID="MONITOR\\AOC2411\\{4d36e96e-e325-11ce-bfc1-08002be10318}\\0003"'
        'bUseVSync=False'
        'ResolutionSizeX=1440'
        'ResolutionSizeY=1080'
        'PreferredFullscreenMode=0'
        ''
        '[ScalabilityGroups]'
        'sg.ViewDistanceQuality=3'
        'sg.AntiAliasingQuality=3'
        'sg.ShadowQuality=3'
        'sg.GlobalIlluminationQuality=3'
        'sg.ReflectionQuality=3'
        'sg.PostProcessQuality=3'
        'sg.TextureQuality=0'
        'sg.EffectsQuality=3'
        'sg.FoliageQuality=3'
        'sg.ShadingQuality=3'
        ''
        '[/Script/Engine.GameUserSettings]'
        'bUseDesiredScreenHeight=False'
    ) -join "`r`n"

    $out = Optimize-GameUserSettingsContent -Content $sampleIni

    # Preserved user settings
    Assert-True ($out -match 'ResolutionSizeX=1440') 'ResolutionSizeX=1440 must be preserved'
    Assert-True ($out -match 'ResolutionSizeY=1080') 'ResolutionSizeY=1080 must be preserved'
    Assert-True ($out -match 'PreferredFullscreenMode=0') 'PreferredFullscreenMode=0 must be preserved'
    Assert-True ($out -match 'bUseVSync=False') 'bUseVSync=False must be preserved'
    Assert-True ($out -match 'MONITOR\\\\AOC2411') 'Monitor Device ID must be preserved'
    Assert-True ($out -match 'bUseDesiredScreenHeight=False') 'Engine.GameUserSettings section must be preserved'

    # Balanced Max FPS ScalabilityGroups
    Assert-True ($out -match '(?m)^sg\.ViewDistanceQuality=1\r?$') 'sg.ViewDistanceQuality must be 1'
    foreach ($k in @(
        'sg.AntiAliasingQuality',
        'sg.ShadowQuality',
        'sg.GlobalIlluminationQuality',
        'sg.ReflectionQuality',
        'sg.PostProcessQuality',
        'sg.TextureQuality',
        'sg.EffectsQuality',
        'sg.FoliageQuality',
        'sg.ShadingQuality'
    )) {
        Assert-True ($out -match "(?m)^$([regex]::Escape($k))=0\r?$") "$k must be 0"
    }
}

# Test 3 (AC-02): Creates missing [ScalabilityGroups] and is strictly idempotent
Invoke-TestCase -Name 'AC-02: Adds missing [ScalabilityGroups] and is idempotent across repeated runs' -TestBlock {
    $minimalIni = @(
        '[/Script/ShooterGame.ShooterGameUserSettings]'
        'ResolutionSizeX=1440'
        'ResolutionSizeY=1080'
        ''
        '[/Script/Engine.GameUserSettings]'
        'bUseDesiredScreenHeight=False'
    ) -join "`r`n"

    $first = Optimize-GameUserSettingsContent -Content $minimalIni
    $second = Optimize-GameUserSettingsContent -Content $first

    Assert-Equal $first $second 'Second run must be byte-identical to first run'
    $sectionMatches = [regex]::Matches($second, '(?m)^\[ScalabilityGroups\]\r?$')
    Assert-Equal 1 $sectionMatches.Count '[ScalabilityGroups] must appear exactly once'
    Assert-True ($second -match '(?m)^sg\.ViewDistanceQuality=1\r?$') 'sg.ViewDistanceQuality=1 must exist'
    Assert-True ($second -match '(?m)^sg\.ShadingQuality=0\r?$') 'sg.ShadingQuality=0 must exist'
}

# Test 4 (AC-03): Backup and Restore preserves content byte-for-byte even when Read-Only was set
Invoke-TestCase -Name 'AC-03: Backup-FileWithTimestamp and Restore-FromBackupManifest restores Read-Only files cleanly' -TestBlock {
    $tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("valb_test_" + [guid]::NewGuid().ToString('N'))
    $fakeCfgDir = Join-Path $tempRoot 'Config\WindowsClient'
    $fakeBackupDir = Join-Path $tempRoot 'Backups\run1'
    New-Item -ItemType Directory -Path $fakeCfgDir -Force | Out-Null

    try {
        $iniFile = Join-Path $fakeCfgDir 'GameUserSettings.ini'
        $origText = "[/Script/ShooterGame.ShooterGameUserSettings]`r`nResolutionSizeX=1440`r`n[ScalabilityGroups]`r`nsg.ShadowQuality=3`r`n"
        [System.IO.File]::WriteAllText($iniFile, $origText, (New-Object System.Text.UTF8Encoding($false)))

        $manifestPath = Backup-FileWithTimestamp -FilePaths @($iniFile) -BackupDir $fakeBackupDir -Scope 'user'
        Assert-True (Test-Path -LiteralPath $manifestPath) 'Manifest must be created'

        # Simulate optimization + locking Read-Only
        $modText = Optimize-GameUserSettingsContent -Content $origText
        [System.IO.File]::WriteAllText($iniFile, $modText, (New-Object System.Text.UTF8Encoding($false)))
        Set-ItemProperty -LiteralPath $iniFile -Name IsReadOnly -Value $true

        # Restore
        Restore-FromBackupManifest -ManifestPath $manifestPath

        $restoredText = [System.IO.File]::ReadAllText($iniFile, (New-Object System.Text.UTF8Encoding($false)))
        Assert-Equal $origText $restoredText 'Restored file must match original byte-for-byte'
        Assert-True (-not (Get-Item -LiteralPath $iniFile).IsReadOnly) 'ReadOnly flag should be restored to original False'
    } finally {
        if (Test-Path -LiteralPath $tempRoot) {
            Get-ChildItem -LiteralPath $tempRoot -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object { $_.IsReadOnly = $false }
            Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

# Test 5 (AC-04): Negative / Security Guardrails
Invoke-TestCase -Name 'AC-04: Rejects empty INI, RiotUserSettings.ini, and protected services (vgc/vgk/WinDefend)' -TestBlock {
    Assert-Throws { Optimize-GameUserSettingsContent -Content '   ' } 'empty'
    Assert-Throws { Assert-SafeConfigFile -Path 'C:\Users\Test\AppData\Local\VALORANT\Saved\Config\abc\Windows\RiotUserSettings.ini' } 'GameUserSettings\.ini'
    Assert-Throws { Assert-SafeServiceName -ServiceName 'vgc' } 'not in the allowed'
    Assert-Throws { Assert-SafeServiceName -ServiceName 'vgk' } 'not in the allowed'
    Assert-Throws { Assert-SafeServiceName -ServiceName 'WinDefend' } 'not in the allowed'
    Assert-Throws { Assert-SafeServiceName -ServiceName 'NVDisplay.ContainerLocalSystem' } 'not in the allowed'

    # Allowed items must pass
    Assert-SafeConfigFile -Path 'C:\Users\Test\AppData\Local\VALORANT\Saved\Config\WindowsClient\GameUserSettings.ini'
    Assert-SafeServiceName -ServiceName 'SysMain'
    Assert-SafeServiceName -ServiceName 'WSearch'
}

# Test 6 (AC-06): All toolkit scripts exist and parse with 0 PowerShell AST syntax errors
Invoke-TestCase -Name 'AC-06: All PowerShell scripts exist and have zero syntax errors' -TestBlock {
    $expectedFiles = @(
        'lib\ValorantOptimizer.psm1',
        'apply-user-optimizations.ps1',
        'apply-admin-optimizations.ps1',
        'revert-all.ps1'
    )
    foreach ($rel in $expectedFiles) {
        $full = Join-Path $RepoRoot $rel
        Assert-True (Test-Path -LiteralPath $full) "Missing required script: $rel"
        $tokens = $null
        $errors = $null
        [System.Management.Automation.Language.Parser]::ParseFile($full, [ref]$tokens, [ref]$errors) | Out-Null
        Assert-Equal 0 $errors.Count "Syntax errors in ${rel}: $($errors -join '; ')"
    }
}

# Test 7 (AC-04): Out-of-scope protections (scripts must NOT touch DiscordCanary or DXCache or Vanguard)
Invoke-TestCase -Name 'AC-04: Scripts respect Out-of-Scope (no DiscordCanary removal, no DXCache deletion, no Vanguard tampering)' -TestBlock {
    foreach ($rel in @('apply-user-optimizations.ps1', 'apply-admin-optimizations.ps1', 'revert-all.ps1')) {
        $full = Join-Path $RepoRoot $rel
        Assert-True (Test-Path -LiteralPath $full) "Missing script: $rel"
        $code = Get-Content -LiteralPath $full -Raw
        Assert-True ($code -notmatch 'DiscordCanary') "$rel must not touch DiscordCanary"
        Assert-True ($code -notmatch 'DXCache') "$rel must not touch NVIDIA DXCache"
        Assert-True ($code -notmatch 'Set-Service\s+.*\bvgc\b') "$rel must never modify vgc"
        Assert-True ($code -notmatch 'Stop-Service\s+.*\bvgc\b') "$rel must never stop vgc"
    }
}

# Test 8 (AC-03 / Admin Backup & DWORD conversion): Empty FilePaths backup + 0xFFFFFFFF DWord conversion + HKCU snapshot rollback
Invoke-TestCase -Name 'AC-03: Supports empty-file Admin manifest, 0xFFFFFFFF DWORD conversion, and HKCU Registry rollback' -TestBlock {
    Assert-Equal (-1) (Convert-UInt32ToRegistryDWord -Value 4294967295) '4294967295 (0xFFFFFFFF) must map to Int32 -1 for PS5.1 Registry DWord'
    Assert-Equal 10 (Convert-UInt32ToRegistryDWord -Value 10) '10 must map to Int32 10'
    Assert-Throws { Convert-UInt32ToRegistryDWord -Value 9999999999 } 'out of 32-bit'

    $tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("valb_regtest_" + [guid]::NewGuid().ToString('N'))
    $testRegPath = "HKCU:\Software\VALB_UnitTest_" + [guid]::NewGuid().ToString('N')
    try {
        New-Item -Path $testRegPath -Force | Out-Null
        New-ItemProperty -LiteralPath $testRegPath -Name 'ExistingVal' -Value 20 -PropertyType DWord -Force | Out-Null

        $snaps = @(
            (Get-RegistryValueSnapshot -Path $testRegPath -Name 'ExistingVal'),
            (Get-RegistryValueSnapshot -Path $testRegPath -Name 'NewAddedVal')
        )
        $manifestPath = Backup-FileWithTimestamp -FilePaths @() -BackupDir $tempRoot -Scope 'user' -RegistrySnapshots $snaps
        Assert-True (Test-Path -LiteralPath $manifestPath) 'Empty-file manifest must be created cleanly'

        # Mutate registry
        New-ItemProperty -LiteralPath $testRegPath -Name 'ExistingVal' -Value 10 -PropertyType DWord -Force | Out-Null
        New-ItemProperty -LiteralPath $testRegPath -Name 'NewAddedVal' -Value 'GpuPreference=2;' -PropertyType String -Force | Out-Null

        # Restore
        Restore-FromBackupManifest -ManifestPath $manifestPath

        $restoredExisting = (Get-ItemProperty -LiteralPath $testRegPath -Name 'ExistingVal').ExistingVal
        Assert-Equal 20 $restoredExisting 'ExistingVal must be restored to 20'
        $item = Get-Item -LiteralPath $testRegPath
        Assert-True (-not (@($item.GetValueNames()) -contains 'NewAddedVal')) 'NewAddedVal (previously absent) must be removed on restore'
    } finally {
        if (Test-Path -LiteralPath $testRegPath) { Remove-Item -LiteralPath $testRegPath -Recurse -Force -ErrorAction SilentlyContinue }
        if (Test-Path -LiteralPath $tempRoot) { Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

# Test 9 (AC-04): Running apply-admin-optimizations.ps1 without Admin must fail cleanly with exit code != 0
Invoke-TestCase -Name 'AC-04: apply-admin-optimizations.ps1 blocks non-admin execution with non-zero exit code' -TestBlock {
    if (Test-IsAdministrator) {
        Write-Host '  (Running elevated; verified Test-IsAdministrator returns True)' -ForegroundColor DarkGray
        return
    }
    $adminScript = Join-Path $RepoRoot 'apply-admin-optimizations.ps1'
    $proc = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$adminScript`"") -Wait -PassThru -WindowStyle Hidden
    Assert-True ($proc.ExitCode -ne 0) "Expected non-zero exit code for non-admin run, got $($proc.ExitCode)"
}

# Test 10 (AC-06): apply-user-optimizations.ps1 and revert-all.ps1 execute cleanly under -WhatIf via powershell.exe -File
Invoke-TestCase -Name 'AC-06: User and revert scripts support -WhatIf cleanly under PowerShell 5.1 -File invocation' -TestBlock {
    $tempBackup = Join-Path ([System.IO.Path]::GetTempPath()) ("valb_whatif_" + [guid]::NewGuid().ToString('N'))
    try {
        $userScript = Join-Path $RepoRoot 'apply-user-optimizations.ps1'
        $p1 = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$userScript`"", '-WhatIf', '-BackupRoot', "`"$tempBackup`"") -Wait -PassThru -WindowStyle Hidden
        Assert-Equal 0 $p1.ExitCode "apply-user-optimizations.ps1 -WhatIf failed with exit code $($p1.ExitCode)"
        Assert-True (-not (Test-Path -LiteralPath $tempBackup)) '-WhatIf must not create backup directory'

        $revScript = Join-Path $RepoRoot 'revert-all.ps1'
        $p2 = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$revScript`"", '-WhatIf', '-BackupRoot', "`"$tempBackup`"") -Wait -PassThru -WindowStyle Hidden
        Assert-Equal 0 $p2.ExitCode "revert-all.ps1 -WhatIf failed with exit code $($p2.ExitCode)"
    } finally {
        if (Test-Path -LiteralPath $tempBackup) { Remove-Item -LiteralPath $tempBackup -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

Write-Host ""
Write-Host ("=== Test Summary: {0} Passed, {1} Failed ===" -f $script:Passed, $script:Failed) -ForegroundColor $(if ($script:Failed -eq 0) { 'Green' } else { 'Red' })
if ($script:Failed -gt 0) {
    exit 1
}
exit 0

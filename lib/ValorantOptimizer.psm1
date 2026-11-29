#Requires -Version 5.1
Set-StrictMode -Version Latest

$script:AllowedServiceNames = @('SysMain', 'WSearch')

$script:BalancedScalabilityGroups = [ordered]@{
    'sg.ViewDistanceQuality'       = '1'
    'sg.AntiAliasingQuality'       = '0'
    'sg.ShadowQuality'             = '0'
    'sg.GlobalIlluminationQuality' = '0'
    'sg.ReflectionQuality'         = '0'
    'sg.PostProcessQuality'        = '0'
    'sg.TextureQuality'            = '0'
    'sg.EffectsQuality'            = '0'
    'sg.FoliageQuality'            = '0'
    'sg.ShadingQuality'            = '0'
}

function Test-IsAdministrator {
    [CmdletBinding()]
    [OutputType([bool])]
    param()
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Assert-SafeConfigFile {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Path
    )
    if ([string]::IsNullOrWhiteSpace($Path)) {
        throw 'Config file path cannot be empty.'
    }
    $leaf = Split-Path -Leaf $Path
    if ($leaf -ine 'GameUserSettings.ini') {
        throw "Refusing to modify [$Path]: only GameUserSettings.ini is permitted (RiotUserSettings.ini and other files are protected)."
    }
}

function Assert-SafeServiceName {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$ServiceName
    )
    if ([string]::IsNullOrWhiteSpace($ServiceName)) {
        throw 'Service name cannot be empty.'
    }
    if ($script:AllowedServiceNames -notcontains $ServiceName) {
        throw "Refusing to modify service [$ServiceName]: service is not in the allowed whitelist ($($script:AllowedServiceNames -join ', '))."
    }
}

function Convert-UInt32ToRegistryDWord {
    [CmdletBinding()]
    [OutputType([int])]
    param(
        [Parameter(Mandatory)][int64]$Value
    )
    if ($Value -lt [int32]::MinValue -or $Value -gt [uint32]::MaxValue) {
        throw "Value [$Value] is out of 32-bit Registry DWORD range."
    }
    if ($Value -gt [int32]::MaxValue) {
        return [BitConverter]::ToInt32([BitConverter]::GetBytes([uint32]$Value), 0)
    }
    return [int32]$Value
}

function Get-BalancedScalabilityProfile {
    [CmdletBinding()]
    param()
    $copy = [ordered]@{}
    foreach ($k in $script:BalancedScalabilityGroups.Keys) {
        $copy[$k] = $script:BalancedScalabilityGroups[$k]
    }
    return $copy
}

function Optimize-GameUserSettingsContent {
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Mandatory)][AllowEmptyString()][string]$Content
    )

    if ([string]::IsNullOrWhiteSpace($Content)) {
        throw 'GameUserSettings.ini content cannot be empty.'
    }

    $normalized = $Content -replace "`r`n", "`n" -replace "`r", "`n"
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($l in ($normalized -split "`n")) {
        $lines.Add($l) | Out-Null
    }

    # Trim trailing empty lines so appending/rewriting is strictly idempotent
    while ($lines.Count -gt 0 -and $lines[$lines.Count - 1] -eq '') {
        $lines.RemoveAt($lines.Count - 1)
    }

    $target = $script:BalancedScalabilityGroups
    $output = New-Object System.Collections.Generic.List[string]
    $inScalability = $false
    $foundScalability = $false
    $writtenKeys = New-Object System.Collections.Generic.HashSet[string]([System.StringComparer]::OrdinalIgnoreCase)

    $flushMissingKeys = {
        foreach ($k in $target.Keys) {
            if (-not $writtenKeys.Contains($k)) {
                $output.Add("$k=$($target[$k])") | Out-Null
                $writtenKeys.Add($k) | Out-Null
            }
        }
    }

    foreach ($line in $lines) {
        if ($line -match '^\s*\[([^\]]+)\]\s*$') {
            $sectionName = $Matches[1].Trim()
            if ($inScalability) {
                # Before leaving [ScalabilityGroups], insert any missing sg.* keys right before trailing blank lines
                $trailingBlanks = 0
                while ($output.Count -gt 0 -and $output[$output.Count - 1] -eq '') {
                    $output.RemoveAt($output.Count - 1)
                    $trailingBlanks++
                }
                & $flushMissingKeys
                for ($b = 0; $b -lt $trailingBlanks; $b++) {
                    $output.Add('') | Out-Null
                }
                $inScalability = $false
            }

            if ($sectionName -ieq 'ScalabilityGroups') {
                if (-not $foundScalability) {
                    $foundScalability = $true
                    $inScalability = $true
                    $output.Add('[ScalabilityGroups]') | Out-Null
                } else {
                    # Skip duplicate [ScalabilityGroups] headers if corrupted INI had two
                    $inScalability = $true
                }
                continue
            }

            $output.Add($line) | Out-Null
            continue
        }

        if ($inScalability) {
            if ($line -match '^\s*([^=;\s]+)\s*=\s*(.*)$') {
                $key = $Matches[1].Trim()
                if ($target.Contains($key)) {
                    if (-not $writtenKeys.Contains($key)) {
                        $output.Add("$key=$($target[$key])") | Out-Null
                        $writtenKeys.Add($key) | Out-Null
                    }
                    continue
                }
            }
            $output.Add($line) | Out-Null
            continue
        }

        $output.Add($line) | Out-Null
    }

    if ($inScalability) {
        while ($output.Count -gt 0 -and $output[$output.Count - 1] -eq '') {
            $output.RemoveAt($output.Count - 1)
        }
        & $flushMissingKeys
    } elseif (-not $foundScalability) {
        $output.Add('') | Out-Null
        $output.Add('[ScalabilityGroups]') | Out-Null
        & $flushMissingKeys
    }

    return (($output.ToArray() -join "`r`n") + "`r`n")
}

function Get-ActiveValorantConfigPaths {
    [CmdletBinding()]
    [OutputType([string[]])]
    param(
        [string]$ConfigRoot = (Join-Path $env:LOCALAPPDATA 'VALORANT\Saved\Config')
    )
    if (-not (Test-Path -LiteralPath $ConfigRoot)) {
        return @()
    }
    $found = @(
        Get-ChildItem -LiteralPath $ConfigRoot -Filter 'GameUserSettings.ini' -Recurse -File -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -notmatch '\\CrashReportClient\\' } |
            Select-Object -ExpandProperty FullName
    )
    return $found
}

function Resolve-ValorantExePath {
    [CmdletBinding()]
    [OutputType([string])]
    param()

    $metaFile = 'C:\ProgramData\Riot Games\Metadata\valorant.live\valorant.live.product_settings.yaml'
    if (Test-Path -LiteralPath $metaFile) {
        $match = Select-String -LiteralPath $metaFile -Pattern 'product_install_full_path:\s*"?([^"\r\n]+)"?' | Select-Object -First 1
        if ($match) {
            $installRoot = ($match.Matches[0].Groups[1].Value.Trim()) -replace '/', '\'
            $candidate = Join-Path $installRoot 'ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe'
            if (Test-Path -LiteralPath $candidate) {
                return $candidate
            }
        }
    }

    foreach ($fallback in @(
        'E:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe',
        'C:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe',
        'D:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe'
    )) {
        if (Test-Path -LiteralPath $fallback) {
            return $fallback
        }
    }
    return ''
}

function Get-RegistryValueSnapshot {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$Name
    )
    $keyExisted = Test-Path -LiteralPath $Path
    $existed = $false
    $value = $null
    $kind = $null

    if ($keyExisted) {
        $item = Get-Item -LiteralPath $Path -ErrorAction SilentlyContinue
        if ($item) {
            $propNames = @($item.GetValueNames())
            if ($propNames -contains $Name) {
                $existed = $true
                $value = $item.GetValue($Name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
                $kind = $item.GetValueKind($Name).ToString()
            }
        }
    }

    return [PSCustomObject]@{
        Path       = $Path
        Name       = $Name
        KeyExisted = $keyExisted
        Existed    = $existed
        Value      = $value
        Kind       = $kind
    }
}

function Set-RegistryValueFromSnapshot {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]$Snapshot
    )
    $regPath = $Snapshot.Path
    $name = $Snapshot.Name

    if (-not $Snapshot.Existed) {
        if (Test-Path -LiteralPath $regPath) {
            $item = Get-Item -LiteralPath $regPath -ErrorAction SilentlyContinue
            if ($item -and (@($item.GetValueNames()) -contains $name)) {
                Remove-ItemProperty -LiteralPath $regPath -Name $name -ErrorAction Stop
            }
        }
        return
    }

    if (-not (Test-Path -LiteralPath $regPath)) {
        New-Item -Path $regPath -Force | Out-Null
    }

    $propType = switch ($Snapshot.Kind) {
        'DWord'        { 'DWord' }
        'QWord'        { 'QWord' }
        'ExpandString' { 'ExpandString' }
        'MultiString'  { 'MultiString' }
        'Binary'       { 'Binary' }
        default        { 'String' }
    }

    $val = $Snapshot.Value
    if ($propType -eq 'DWord' -and $null -ne $val) {
        $val = Convert-UInt32ToRegistryDWord -Value ([int64]$val)
    }

    New-ItemProperty -LiteralPath $regPath -Name $name -Value $val -PropertyType $propType -Force | Out-Null
}

function Backup-FileWithTimestamp {
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [AllowEmptyCollection()][string[]]$FilePaths = @(),
        [Parameter(Mandatory)][string]$BackupDir,
        [ValidateSet('user', 'admin')][string]$Scope = 'user',
        [AllowEmptyCollection()][object[]]$RegistrySnapshots = @(),
        [AllowEmptyCollection()][object[]]$ServiceSnapshots = @()
    )

    if (-not (Test-Path -LiteralPath $BackupDir)) {
        New-Item -ItemType Directory -Path $BackupDir -Force | Out-Null
    }

    $fileEntries = New-Object System.Collections.Generic.List[object]
    $idx = 0
    foreach ($fp in $FilePaths) {
        Assert-SafeConfigFile -Path $fp
        if (-not (Test-Path -LiteralPath $fp)) {
            throw "Cannot backup missing file: $fp"
        }
        $idx++
        $item = Get-Item -LiteralPath $fp
        $backupName = "file_${idx}_$($item.Name)"
        $destPath = Join-Path $BackupDir $backupName
        Copy-Item -LiteralPath $fp -Destination $destPath -Force
        # Ensure backup copy itself is writable for clean management
        $destItem = Get-Item -LiteralPath $destPath
        if ($destItem.IsReadOnly) { $destItem.IsReadOnly = $false }

        $fileEntries.Add([PSCustomObject]@{
            OriginalPath = $fp
            BackupFile   = $backupName
            WasReadOnly  = [bool]$item.IsReadOnly
        }) | Out-Null
    }

    $manifest = [PSCustomObject]@{
        SchemaVersion     = 1
        Scope             = $Scope
        CreatedAtUtc      = (Get-Date).ToUniversalTime().ToString('o')
        Files             = @($fileEntries.ToArray())
        RegistrySnapshots = @($RegistrySnapshots)
        ServiceSnapshots  = @($ServiceSnapshots)
    }

    $manifestPath = Join-Path $BackupDir 'manifest.json'
    $json = $manifest | ConvertTo-Json -Depth 6
    [System.IO.File]::WriteAllText($manifestPath, $json, (New-Object System.Text.UTF8Encoding($false)))
    return $manifestPath
}

function Restore-FromBackupManifest {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$ManifestPath
    )

    if (-not (Test-Path -LiteralPath $ManifestPath)) {
        throw "Backup manifest not found: $ManifestPath"
    }

    $backupDir = Split-Path -Parent $ManifestPath
    $manifest = Get-Content -LiteralPath $ManifestPath -Raw | ConvertFrom-Json

    if ($manifest.Scope -eq 'admin' -and (-not (Test-IsAdministrator))) {
        throw 'Admin manifest requires Administrator privileges to restore HKLM Registry and Windows Services.'
    }

    # 1. Restore files
    foreach ($entry in @($manifest.Files)) {
        if ($null -eq $entry) { continue }
        Assert-SafeConfigFile -Path $entry.OriginalPath
        $src = Join-Path $backupDir $entry.BackupFile
        if (-not (Test-Path -LiteralPath $src)) {
            throw "Backup file missing in archive: $src"
        }

        $parent = Split-Path -Parent $entry.OriginalPath
        if (-not (Test-Path -LiteralPath $parent)) {
            New-Item -ItemType Directory -Path $parent -Force | Out-Null
        }

        if (Test-Path -LiteralPath $entry.OriginalPath) {
            $existing = Get-Item -LiteralPath $entry.OriginalPath
            if ($existing.IsReadOnly) {
                $existing.IsReadOnly = $false
            }
        }

        Copy-Item -LiteralPath $src -Destination $entry.OriginalPath -Force
        Set-ItemProperty -LiteralPath $entry.OriginalPath -Name IsReadOnly -Value ([bool]$entry.WasReadOnly)
    }

    # 2. Restore Registry snapshots
    foreach ($snap in @($manifest.RegistrySnapshots)) {
        if ($null -eq $snap) { continue }
        Set-RegistryValueFromSnapshot -Snapshot $snap
    }

    # 3. Restore Services (whitelisted only)
    foreach ($svcSnap in @($manifest.ServiceSnapshots)) {
        if ($null -eq $svcSnap) { continue }
        Assert-SafeServiceName -ServiceName $svcSnap.Name
        $svc = Get-Service -Name $svcSnap.Name -ErrorAction SilentlyContinue
        if ($svc) {
            Set-Service -Name $svcSnap.Name -StartupType $svcSnap.StartType -ErrorAction Stop
            if ($svcSnap.Status -eq 'Running' -and $svc.Status -ne 'Running') {
                Start-Service -Name $svcSnap.Name -ErrorAction SilentlyContinue
            }
        }
    }
}

Export-ModuleMember -Function @(
    'Test-IsAdministrator',
    'Assert-SafeConfigFile',
    'Assert-SafeServiceName',
    'Convert-UInt32ToRegistryDWord',
    'Get-BalancedScalabilityProfile',
    'Optimize-GameUserSettingsContent',
    'Get-ActiveValorantConfigPaths',
    'Resolve-ValorantExePath',
    'Get-RegistryValueSnapshot',
    'Set-RegistryValueFromSnapshot',
    'Backup-FileWithTimestamp',
    'Restore-FromBackupManifest'
)

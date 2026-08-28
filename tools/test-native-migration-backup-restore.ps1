param(
    [Parameter(Mandatory)]
    [string]$CandidateBinary,
    [Parameter(Mandatory)]
    [string]$EnvFile,
    [Parameter(Mandatory)]
    [string]$OutputDirectory,
    [ValidateRange(1, 1000000)]
    [int]$MaximumFileCount = 100000,
    [ValidateRange(1, 1099511627776)]
    [long]$MaximumTotalBytes = 4GB,
    [ValidateRange(5, 120)]
    [int]$StartupTimeoutSeconds = 60
)

$ErrorActionPreference = 'Stop'
$rust = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$excludedTopLevelDirectories = @('cache', 'logs', 'temp', 'tmp')

function Get-RegularFile([string]$Path, [uint64]$Maximum, [string]$Label) {
    if (-not [IO.Path]::IsPathFullyQualified($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "$Label is unavailable" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or [uint64]$item.Length -gt $Maximum) {
        throw "$Label is invalid"
    }
    return $item
}

function Get-EnvironmentMap([string]$Path) {
    $item = Get-RegularFile $Path 1MB 'environment file'
    $values = @{}
    foreach ($line in Get-Content -LiteralPath $item.FullName -Encoding UTF8) {
        if ($line -match '^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$') {
            $name = $Matches[1]
            if ($values.ContainsKey($name)) { throw "duplicate environment name: $name" }
            $value = $Matches[2].Trim()
            if ($value.Length -ge 2 -and
                (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                 ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            $values[$name] = $value
        }
    }
    return $values
}

function Assert-RegularDirectory([string]$Path, [string]$Label) {
    if (-not [IO.Path]::IsPathFullyQualified($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Container)) { throw "$Label is unavailable" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "$Label is a link"
    }
    return $item.FullName
}

function Get-TreeSnapshot([string]$Root) {
    $rootPath = Assert-RegularDirectory $Root 'tree root'
    $separator = [IO.Path]::DirectorySeparatorChar
    $prefix = $rootPath.TrimEnd('\', '/') + $separator
    $records = [Collections.Generic.List[object]]::new()
    [uint64]$total = 0
    foreach ($item in Get-ChildItem -LiteralPath $rootPath -Recurse -Force) {
        if ($item.LinkType -or
            ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw 'tree contains a link or reparse point'
        }
        if ($item.PSIsContainer) { continue }
        if (-not $item.FullName.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
            throw 'tree item escaped its root'
        }
        $relative = [IO.Path]::GetRelativePath($rootPath, $item.FullName).Replace('\', '/')
        $topLevel = ($relative -split '/', 2)[0]
        if ($topLevel -in $excludedTopLevelDirectories) { continue }
        if ($records.Count -ge $MaximumFileCount) { throw 'tree file count exceeds policy' }
        $total += [uint64]$item.Length
        if ($total -gt [uint64]$MaximumTotalBytes) { throw 'tree byte count exceeds policy' }
        $digest = Get-SharedFileDigest $item.FullName
        $records.Add([pscustomobject]@{
            Relative = $relative
            Length = [int64]$item.Length
            Digest = $digest
        })
    }
    $ordered = @($records | Sort-Object Relative)
    $sha = [Security.Cryptography.IncrementalHash]::CreateHash(
        [Security.Cryptography.HashAlgorithmName]::SHA256)
    try {
        foreach ($record in $ordered) {
            $line = "$($record.Relative)`0$($record.Length)`0$($record.Digest)`n"
            $bytes = [Text.UTF8Encoding]::new($false).GetBytes($line)
            try { $sha.AppendData($bytes) } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
        }
        $digest = [Convert]::ToHexString($sha.GetHashAndReset()).ToLowerInvariant()
    } finally { $sha.Dispose() }
    return [pscustomobject]@{ FileCount = $ordered.Count; TotalBytes = $total; Digest = $digest }
}

function Get-SharedFileDigest([string]$Path) {
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read,
        [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [Convert]::ToHexString($sha.ComputeHash($stream)).ToLowerInvariant() }
    finally { $sha.Dispose(); $stream.Dispose() }
}

function Copy-Tree([string]$Source, [string]$Destination) {
    if (Test-Path -LiteralPath $Destination) { throw 'copy destination already exists' }
    [IO.Directory]::CreateDirectory($Destination) | Out-Null
    foreach ($item in Get-ChildItem -LiteralPath $Source -Recurse -Force -File) {
        $relative = [IO.Path]::GetRelativePath($Source, $item.FullName)
        $normalized = $relative.Replace('\', '/')
        $topLevel = ($normalized -split '/', 2)[0]
        if ($topLevel -in $excludedTopLevelDirectories) { continue }
        $target = [IO.Path]::GetFullPath((Join-Path $Destination $relative))
        $targetPrefix = [IO.Path]::GetFullPath($Destination).TrimEnd('\', '/') +
            [IO.Path]::DirectorySeparatorChar
        if (-not $target.StartsWith($targetPrefix, [StringComparison]::OrdinalIgnoreCase)) {
            throw 'copy item escaped the destination'
        }
        [IO.Directory]::CreateDirectory((Split-Path -Parent $target)) | Out-Null
        $input = [IO.File]::Open($item.FullName, [IO.FileMode]::Open, [IO.FileAccess]::Read,
            [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)
        $output = [IO.File]::Open($target, [IO.FileMode]::CreateNew,
            [IO.FileAccess]::Write, [IO.FileShare]::None)
        try { $input.CopyTo($output); $output.Flush($true) }
        finally { $output.Dispose(); $input.Dispose() }
    }
}

function Get-FreeLoopbackPort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    try { $listener.Start(); return ([Net.IPEndPoint]$listener.LocalEndpoint).Port }
    finally { $listener.Stop() }
}

function Invoke-RestoredReadiness([string]$DataRoot, [string]$Label, [hashtable]$Private) {
    $port = Get-FreeLoopbackPort
    $runtime = Join-Path $scenarioRoot "runtime-$Label"
    [IO.Directory]::CreateDirectory($runtime) | Out-Null
    $cache = Join-Path $runtime 'cache'
    [IO.Directory]::CreateDirectory($cache) | Out-Null
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.Environment.Clear()
    foreach ($name in @('SystemRoot', 'WINDIR', 'PATH', 'TEMP', 'TMP', 'USERPROFILE',
            'APPDATA', 'LOCALAPPDATA', 'ProgramData')) {
        $value = [Environment]::GetEnvironmentVariable($name, 'Process')
        if (-not [string]::IsNullOrWhiteSpace($value)) { $start.Environment[$name] = $value }
    }
    $start.FileName = $binary.FullName
    $start.WorkingDirectory = $runtime
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['GEOSERVER_DATA_DIR'] = $DataRoot
    $start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $cache
    $start.Environment['GEOSERVER_RS_STATE_PATH'] = Join-Path $runtime 'state.json'
    $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$port"
    $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "http://127.0.0.1:$port/ows"
    $start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = 'true'
    if ($Private.ContainsKey('POSTGIS_URL') -and
        -not [string]::IsNullOrWhiteSpace([string]$Private.POSTGIS_URL)) {
        $start.Environment['POSTGIS_URL'] = [string]$Private.POSTGIS_URL
    }
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $start
    $started = $false
    $stdout = $null
    $stderr = $null
    $failure = $null
    try {
        if (-not $process.Start()) {
            $script:stage = "$Label-process-start"
            throw 'restored candidate did not start'
        }
        $started = $true
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
        $ready = $false
        while ([DateTime]::UtcNow -lt $deadline -and -not $process.HasExited) {
            try {
                $response = Invoke-WebRequest -Uri "http://127.0.0.1:$port/health/ready" `
                    -TimeoutSec 2 -SkipHttpErrorCheck
                $ready = [int]$response.StatusCode -eq 200
            } catch { $ready = $false }
            if ($ready) { break }
            Start-Sleep -Milliseconds 200
        }
        if (-not $ready) {
            $failure = if ($process.HasExited) { 'process-exit' } else { 'readiness-timeout' }
        } else {
            $response = Invoke-WebRequest `
                -Uri "http://127.0.0.1:$port/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0" `
                -TimeoutSec 10 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -ne 200) { $failure = 'safe-read-http' }
        }
    } finally {
        if ($started -and -not $process.HasExited) { Stop-Process -Id $process.Id -Force }
        if ($started) { $null = $process.WaitForExit(10000) }
        $captured = ''
        if ($null -ne $stdout) { $captured += $stdout.GetAwaiter().GetResult() }
        if ($null -ne $stderr) { $captured += $stderr.GetAwaiter().GetResult() }
        $process.Dispose()
    }
    foreach ($value in $Private.Values) {
        $privateValue = [string]$value
        if ($privateValue.Length -ge 8 -and
            $captured.Contains($privateValue, [StringComparison]::Ordinal)) {
            $script:stage = "$Label-sensitive-output"
            throw 'restored candidate materialized a private value'
        }
    }
    if ($null -ne $failure) {
        $classification = 'unclassified'
        foreach ($candidate in @(
                [pscustomobject]@{ Pattern = 'OWS bootstrap failed'; Code = 'ows-bootstrap' },
                [pscustomobject]@{ Pattern = 'security bootstrap failed'; Code = 'security-bootstrap' },
                [pscustomobject]@{ Pattern = 'runtime state'; Code = 'runtime-state' },
                [pscustomobject]@{ Pattern = 'tile cache bootstrap failed'; Code = 'tile-cache' },
                [pscustomobject]@{ Pattern = 'invalid tile cache directory'; Code = 'tile-cache-path' },
                [pscustomobject]@{ Pattern = 'data directory unavailable'; Code = 'data-directory' },
                [pscustomobject]@{ Pattern = 'feature-lock backend bootstrap failed'; Code = 'feature-lock' },
                [pscustomobject]@{ Pattern = 'address'; Code = 'listener' })) {
            if ($captured.Contains($candidate.Pattern, [StringComparison]::OrdinalIgnoreCase)) {
                $classification = $candidate.Code
                break
            }
        }
        $script:stage = "$Label-$failure-$classification"
        throw 'restored candidate verification failed'
    }
}

$binary = Get-RegularFile $CandidateBinary 1GB 'candidate binary'
if ($IsWindows) {
    $magic = Get-Content -LiteralPath $binary.FullName -AsByteStream -TotalCount 2
    if ($magic.Count -ne 2 -or $magic[0] -ne 0x4d -or $magic[1] -ne 0x5a) {
        throw 'candidate is not a Windows PE file'
    }
}
$private = Get-EnvironmentMap $EnvFile
if (-not $private.ContainsKey('GEOSERVER_DATA_DIR')) { throw 'GEOSERVER_DATA_DIR is missing' }
$source = Assert-RegularDirectory ([string]$private.GEOSERVER_DATA_DIR) 'source data directory'
$output = [IO.Path]::GetFullPath($OutputDirectory)
$targetRoot = [IO.Path]::GetFullPath((Join-Path $rust 'target')).TrimEnd('\', '/')
if (-not $output.StartsWith($targetRoot + [IO.Path]::DirectorySeparatorChar,
        [StringComparison]::OrdinalIgnoreCase) -or (Test-Path -LiteralPath $output)) {
    throw 'output must be a new directory below target'
}
$scenarioRoot = Join-Path ([IO.Path]::GetTempPath()) `
    ("tastegeo-native-migration-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
$staging = "$output.staging-$PID-$([guid]::NewGuid().ToString('N'))"
try {
    $stage = 'initialize'
    [IO.Directory]::CreateDirectory($scenarioRoot) | Out-Null
    [IO.Directory]::CreateDirectory($staging) | Out-Null
    $migrated = Join-Path $scenarioRoot 'migrated'
    $backup = Join-Path $scenarioRoot 'backup'
    $restored = Join-Path $scenarioRoot 'restored'
    $rollback = Join-Path $scenarioRoot 'rollback'

    $stage = 'snapshot-source-before'
    $sourceBefore = Get-TreeSnapshot $source
    $stage = 'migrate'
    Copy-Tree $source $migrated
    $migratedSnapshot = Get-TreeSnapshot $migrated
    if ($migratedSnapshot.Digest -ne $sourceBefore.Digest) { throw 'migration integrity mismatch' }
    $stage = 'backup'
    Copy-Tree $migrated $backup
    $backupSnapshot = Get-TreeSnapshot $backup
    if ($backupSnapshot.Digest -ne $sourceBefore.Digest) { throw 'backup integrity mismatch' }

    $stage = 'restore'
    $restoreWatch = [Diagnostics.Stopwatch]::StartNew()
    Copy-Tree $backup $restored
    $restoredSnapshot = Get-TreeSnapshot $restored
    Invoke-RestoredReadiness $restored 'restore' $private
    $restoreWatch.Stop()
    if ($restoredSnapshot.Digest -ne $sourceBefore.Digest) { throw 'restore integrity mismatch' }

    $stage = 'rollback'
    $rollbackWatch = [Diagnostics.Stopwatch]::StartNew()
    Copy-Tree $backup $rollback
    $rollbackSnapshot = Get-TreeSnapshot $rollback
    Invoke-RestoredReadiness $rollback 'rollback' $private
    $rollbackWatch.Stop()
    if ($rollbackSnapshot.Digest -ne $sourceBefore.Digest) { throw 'rollback integrity mismatch' }
    $stage = 'snapshot-source-after'
    $sourceAfter = Get-TreeSnapshot $source
    if ($sourceAfter.Digest -ne $sourceBefore.Digest -or
        $sourceAfter.FileCount -ne $sourceBefore.FileCount -or
        $sourceAfter.TotalBytes -ne $sourceBefore.TotalBytes) {
        throw 'source data directory changed during rehearsal'
    }

    $stage = 'write-evidence'
    $evidence = [ordered]@{
        schema_version = 1
        profile = 'native-migration-rehearsal'
        decision = 'pass'
        release_evidence = $false
        source_commit = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
        candidate_binary_sha256 = (Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        source_remained_read_only = $true
        isolated_target_used = $true
        volatile_top_level_directories_excluded = $excludedTopLevelDirectories.Count
        migrated_item_count = $sourceBefore.FileCount
        backup_item_count = $backupSnapshot.FileCount
        restored_item_count = $restoredSnapshot.FileCount
        rollback_item_count = $rollbackSnapshot.FileCount
        tree_digest = $sourceBefore.Digest
        restore_milliseconds = [uint64]$restoreWatch.ElapsedMilliseconds
        rollback_milliseconds = [uint64]$rollbackWatch.ElapsedMilliseconds
        observed_rpo_seconds = 0
        restore_readiness = $true
        rollback_readiness = $true
    }
    $path = Join-Path $staging 'summary.json'
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes(
        (($evidence | ConvertTo-Json -Depth 10) + "`n"))
    $stream = [IO.File]::Open($path, [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
    finally { $stream.Dispose(); [Array]::Clear($bytes, 0, $bytes.Length) }
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'NATIVE_MIGRATION_BACKUP_RESTORE=PASS'
    Write-Output "NATIVE_MIGRATION_ITEM_COUNT=$($sourceBefore.FileCount)"
    Write-Output 'NATIVE_MIGRATION_RELEASE_EVIDENCE=false'
} catch {
    throw "native migration rehearsal failed at stage: $stage"
} finally {
    if (Test-Path -LiteralPath $scenarioRoot) { Remove-Item -LiteralPath $scenarioRoot -Recurse -Force }
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
}

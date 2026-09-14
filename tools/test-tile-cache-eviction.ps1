param(
    [ValidateRange(1024, 65535)][int]$Port = 18097,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$evidence = Join-Path $root 'target\performance-smoke\tile-cache-eviction'
$candidateBase = "http://127.0.0.1:$Port"

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [Regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                return $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

function Get-Metric([string]$Body, [string]$Name) {
    $match = [Regex]::Match($Body, "(?m)^$([Regex]::Escape($Name)) ([0-9]+)$")
    if (-not $match.Success) { throw "required metric is missing: $Name" }
    return [uint64]$match.Groups[1].Value
}

function Start-OwnedCandidate([string]$CacheRoot, [uint64]$MaxTile, [uint64]$MaxTotal) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    Reset-OwnedCandidateEnvironment $start
    $start.FileName = Join-Path $rust 'target\debug\tastegeo-server.exe'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$Port"
    $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$candidateBase/ows"
    $start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = 'true'
    $start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $CacheRoot
    if ($MaxTile -gt 0) {
        $start.Environment['GEOSERVER_RS_TILE_CACHE_MAX_TILE_BYTES'] = $MaxTile.ToString([Globalization.CultureInfo]::InvariantCulture)
        $start.Environment['GEOSERVER_RS_TILE_CACHE_MAX_TOTAL_BYTES'] = $MaxTotal.ToString([Globalization.CultureInfo]::InvariantCulture)
    }
    $candidate = [Diagnostics.Process]::new()
    $candidate.StartInfo = $start
    if (-not $candidate.Start()) { throw 'candidate process start failed' }
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    do {
        if ($candidate.HasExited) { throw 'candidate exited during startup' }
        try {
            $ready = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$ready.StatusCode -eq 200) { return $candidate }
        } catch { }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    if (-not $candidate.HasExited) { Stop-Process -Id $candidate.Id -Force }
    throw 'candidate readiness timeout'
}

function Stop-OwnedCandidate([Diagnostics.Process]$Candidate) {
    if ($null -ne $Candidate -and -not $Candidate.HasExited) {
        Stop-Process -Id $Candidate.Id -Force
        $Candidate.WaitForExit(5000) | Out-Null
    }
}

foreach ($name in 'GEOSERVER_DATA_DIR','POSTGIS_URL') {
    $value = Get-Setting $name
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$name is missing" }
    [Environment]::SetEnvironmentVariable($name, $value, 'Process')
}

& cargo build --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-server --quiet
if ($LASTEXITCODE -ne 0) { throw 'tile cache eviction build failed' }

$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$cacheBase = [IO.Path]::GetFullPath((Join-Path $temporaryBase ("geoserver-rs-eviction-cache-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))))
$dataDirRoot = [IO.Path]::GetFullPath((Get-Setting 'GEOSERVER_DATA_DIR')).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$separator = [IO.Path]::DirectorySeparatorChar
if (-not $cacheBase.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase) -or
    $cacheBase.StartsWith("$dataDirRoot$separator", [StringComparison]::OrdinalIgnoreCase)) {
    throw 'temporary cache root is outside the isolated boundary'
}
$probeRoot = Join-Path $cacheBase 'probe'
$runRoot = Join-Path $cacheBase 'run'
$failureRoot = Join-Path $cacheBase 'failure'
$obstructionRoot = Join-Path $cacheBase 'obstruction'
New-Item -ItemType Directory -Path $probeRoot,$runRoot,$failureRoot,$obstructionRoot | Out-Null

$tileA = $null
$tileB = $null
$probe = $null
$candidate = $null
$probeA = $null
$probeB = $null
try {
    $probe = Start-OwnedCandidate $probeRoot 0 0
    $capabilities = Invoke-WebRequest -Uri "$candidateBase/gwc/service/wmts?SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0" -TimeoutSec 15 -SkipHttpErrorCheck
    if ([int]$capabilities.StatusCode -ne 200) { throw 'WMTS capabilities probe failed' }
    $layerBlock = $null
    foreach ($match in [Regex]::Matches($capabilities.Content, '(?s)<Layer>.*?</Layer>')) {
        if ($match.Value -match '<ows:Identifier>nurc:Img_Sample</ows:Identifier>') {
            $layerBlock = $match.Value
            break
        }
    }
    if ([string]::IsNullOrEmpty($layerBlock)) { throw 'probe layer limits are missing' }
    foreach ($match in [Regex]::Matches($layerBlock, '(?s)<TileMatrixLimits>.*?</TileMatrixLimits>')) {
        $block = $match.Value
        $matrixMatch = [Regex]::Match($block, '<TileMatrix>([^<]+)</TileMatrix>')
        $minRowMatch = [Regex]::Match($block, '<MinTileRow>([0-9]+)</MinTileRow>')
        $maxRowMatch = [Regex]::Match($block, '<MaxTileRow>([0-9]+)</MaxTileRow>')
        $minColMatch = [Regex]::Match($block, '<MinTileCol>([0-9]+)</MinTileCol>')
        $maxColMatch = [Regex]::Match($block, '<MaxTileCol>([0-9]+)</MaxTileCol>')
        if (-not ($matrixMatch.Success -and $minRowMatch.Success -and $maxRowMatch.Success -and $minColMatch.Success -and $maxColMatch.Success)) { continue }
        [uint64]$minRow = $minRowMatch.Groups[1].Value
        [uint64]$maxRow = $maxRowMatch.Groups[1].Value
        [uint64]$minCol = $minColMatch.Groups[1].Value
        [uint64]$maxCol = $maxColMatch.Groups[1].Value
        if ($minCol -lt $maxCol -or $minRow -lt $maxRow) {
            $matrix = [Uri]::EscapeDataString($matrixMatch.Groups[1].Value)
            $rowA = $minRow
            $colA = $minCol
            $rowB = if ($minCol -lt $maxCol) { $minRow } else { $minRow + 1 }
            $colB = if ($minCol -lt $maxCol) { $minCol + 1 } else { $minCol }
            $common = "$candidateBase/gwc/service/wmts?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=nurc%3AImg_Sample&STYLE=raster&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=$matrix"
            $tileA = "$common&TILEROW=$rowA&TILECOL=$colA"
            $tileB = "$common&TILEROW=$rowB&TILECOL=$colB"
            break
        }
    }
    if ([string]::IsNullOrEmpty($tileA) -or [string]::IsNullOrEmpty($tileB)) {
        throw 'probe layer has no two-tile matrix limit'
    }
    $responseA = Invoke-WebRequest -Uri $tileA -TimeoutSec 15 -SkipHttpErrorCheck
    $responseB = Invoke-WebRequest -Uri $tileB -TimeoutSec 15 -SkipHttpErrorCheck
    if ([int]$responseA.StatusCode -ne 200 -or [int]$responseB.StatusCode -ne 200) { throw 'probe tile request failed' }
    [byte[]]$probeA = $responseA.Content
    [byte[]]$probeB = $responseB.Content
    $probeEntries = @(Get-ChildItem -LiteralPath $probeRoot -Recurse -File -Filter '*.tile')
    if ($probeEntries.Count -ne 2) { throw 'probe cache entry cardinality mismatch' }
    $layerDirectoryName = $probeEntries[0].Directory.Name
    if ($layerDirectoryName -notmatch '^[0-9a-f]{64}$') { throw 'probe cache layout is invalid' }
    [uint64]$maxEntry = ($probeEntries | Measure-Object -Property Length -Maximum).Maximum
    [uint64]$maxTile = [Math]::Max($probeA.LongLength, $probeB.LongLength)
    if ($maxEntry -le $maxTile -or $maxEntry -gt 1099511627776 -or $maxTile -gt 67108864) {
        throw 'probe tile size is outside the supported cache limits'
    }
    Stop-OwnedCandidate $probe
    $probe = $null

    $candidate = Start-OwnedCandidate $runRoot $maxTile $maxEntry
    $firstA = Invoke-WebRequest -Uri $tileA -TimeoutSec 15 -SkipHttpErrorCheck
    $firstB = Invoke-WebRequest -Uri $tileB -TimeoutSec 15 -SkipHttpErrorCheck
    $hitB = Invoke-WebRequest -Uri $tileB -TimeoutSec 15 -SkipHttpErrorCheck
    $secondA = Invoke-WebRequest -Uri $tileA -TimeoutSec 15 -SkipHttpErrorCheck
    foreach ($response in $firstA,$firstB,$hitB,$secondA) {
        if ([int]$response.StatusCode -ne 200) { throw 'eviction tile request failed' }
    }
    if (-not [Linq.Enumerable]::SequenceEqual($probeA, [byte[]]$firstA.Content) -or
        -not [Linq.Enumerable]::SequenceEqual($probeB, [byte[]]$firstB.Content) -or
        -not [Linq.Enumerable]::SequenceEqual($probeB, [byte[]]$hitB.Content) -or
        -not [Linq.Enumerable]::SequenceEqual($probeA, [byte[]]$secondA.Content)) {
        throw 'eviction changed tile integrity'
    }
    $entries = @(Get-ChildItem -LiteralPath $runRoot -Recurse -File -Filter '*.tile')
    if ($entries.Count -ne 1) { throw 'quota did not retain exactly one entry' }
    $metrics = Invoke-WebRequest -Uri "$candidateBase/metrics" -TimeoutSec 5 -SkipHttpErrorCheck
    if ([int]$metrics.StatusCode -ne 200) { throw 'candidate metrics request failed' }
    $hits = Get-Metric $metrics.Content 'geoserver_tile_cache_hits_total'
    $misses = Get-Metric $metrics.Content 'geoserver_tile_cache_misses_total'
    $errors = Get-Metric $metrics.Content 'geoserver_tile_cache_errors_total'
    $writes = Get-Metric $metrics.Content 'geoserver_tile_cache_writes_total'
    $evictions = Get-Metric $metrics.Content 'geoserver_tile_cache_evictions_total'
    $occupancy = Get-Metric $metrics.Content 'geoserver_tile_cache_occupancy_bytes'
    if ($hits -ne 1 -or $misses -ne 6 -or $errors -ne 0 -or $writes -ne 3 -or
        $evictions -ne 2 -or $occupancy -eq 0 -or $occupancy -gt $maxEntry) {
        throw "quota eviction metrics are inconsistent (hits=$hits misses=$misses errors=$errors writes=$writes evictions=$evictions occupancy_nonzero=$($occupancy -gt 0) within_quota=$($occupancy -le $maxEntry))"
    }

    Stop-OwnedCandidate $candidate
    $candidate = Start-OwnedCandidate $failureRoot $maxTile $maxTile
    $failed = Invoke-WebRequest -Uri $tileA -TimeoutSec 15 -SkipHttpErrorCheck
    if ([int]$failed.StatusCode -ne 400 -or
        $failed.Content -notmatch 'exceptionCode="NoApplicableCode"' -or
        $failed.Content.Contains($failureRoot, [StringComparison]::OrdinalIgnoreCase)) {
        throw "quota exhaustion error mismatch (status=$([int]$failed.StatusCode) expected_code=$($failed.Content -match 'exceptionCode=\"NoApplicableCode\"') disclosed_path=$($failed.Content.Contains($failureRoot, [StringComparison]::OrdinalIgnoreCase)))"
    }
    $failureMetrics = Invoke-WebRequest -Uri "$candidateBase/metrics" -TimeoutSec 5 -SkipHttpErrorCheck
    $failureWrites = Get-Metric $failureMetrics.Content 'geoserver_tile_cache_writes_total'
    $failureWriteErrors = Get-Metric $failureMetrics.Content 'geoserver_tile_cache_write_errors_total'
    $failureOccupancy = Get-Metric $failureMetrics.Content 'geoserver_tile_cache_occupancy_bytes'
    if ($failureWrites -ne 0 -or $failureWriteErrors -ne 1 -or $failureOccupancy -ne 0 -or
        @(Get-ChildItem -LiteralPath $failureRoot -Recurse -File -Filter '*.tile').Count -ne 0) {
        throw 'quota exhaustion left a published entry or inconsistent metrics'
    }

    Stop-OwnedCandidate $candidate
    $candidate = Start-OwnedCandidate $failureRoot $maxTile $maxEntry
    $recovered = Invoke-WebRequest -Uri $tileA -TimeoutSec 15 -SkipHttpErrorCheck
    if ([int]$recovered.StatusCode -ne 200 -or
        -not [Linq.Enumerable]::SequenceEqual($probeA, [byte[]]$recovered.Content)) {
        throw 'quota recovery did not restore tile integrity'
    }
    $recoveryMetrics = Invoke-WebRequest -Uri "$candidateBase/metrics" -TimeoutSec 5 -SkipHttpErrorCheck
    $recoveryWrites = Get-Metric $recoveryMetrics.Content 'geoserver_tile_cache_writes_total'
    $recoveryWriteErrors = Get-Metric $recoveryMetrics.Content 'geoserver_tile_cache_write_errors_total'
    $recoveryOccupancy = Get-Metric $recoveryMetrics.Content 'geoserver_tile_cache_occupancy_bytes'
    if ($recoveryWrites -ne 1 -or $recoveryWriteErrors -ne 0 -or
        $recoveryOccupancy -eq 0 -or $recoveryOccupancy -gt $maxEntry) {
        throw 'quota recovery metrics are inconsistent'
    }

    Stop-OwnedCandidate $candidate
    $blocker = [IO.Path]::GetFullPath((Join-Path $obstructionRoot $layerDirectoryName))
    if (-not $blocker.StartsWith("$obstructionRoot$separator", [StringComparison]::OrdinalIgnoreCase)) {
        throw 'obstruction path escaped the isolated cache root'
    }
    [IO.File]::WriteAllBytes($blocker, [byte[]](0x01))
    $candidate = Start-OwnedCandidate $obstructionRoot $maxTile $maxEntry
    $obstructed = Invoke-WebRequest -Uri $tileA -TimeoutSec 15 -SkipHttpErrorCheck
    if ([int]$obstructed.StatusCode -ne 400 -or
        $obstructed.Content -notmatch 'exceptionCode="NoApplicableCode"' -or
        $obstructed.Content.Contains($obstructionRoot, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'filesystem obstruction did not return the stable non-disclosing OGC error'
    }
    $obstructedMetrics = Invoke-WebRequest -Uri "$candidateBase/metrics" -TimeoutSec 5 -SkipHttpErrorCheck
    $obstructedWrites = Get-Metric $obstructedMetrics.Content 'geoserver_tile_cache_writes_total'
    $obstructedWriteErrors = Get-Metric $obstructedMetrics.Content 'geoserver_tile_cache_write_errors_total'
    if ($obstructedWrites -ne 0 -or $obstructedWriteErrors -ne 1 -or
        @(Get-ChildItem -LiteralPath $obstructionRoot -Recurse -File -Filter '*.tile').Count -ne 0) {
        throw 'filesystem obstruction left a partial tile or inconsistent metrics'
    }
    Remove-Item -LiteralPath $blocker -Force
    $sameProcessRecovery = Invoke-WebRequest -Uri $tileA -TimeoutSec 15 -SkipHttpErrorCheck
    if ([int]$sameProcessRecovery.StatusCode -ne 200 -or
        -not [Linq.Enumerable]::SequenceEqual($probeA, [byte[]]$sameProcessRecovery.Content)) {
        throw 'same-process obstruction recovery changed tile integrity'
    }
    $sameProcessMetrics = Invoke-WebRequest -Uri "$candidateBase/metrics" -TimeoutSec 5 -SkipHttpErrorCheck
    $sameProcessWrites = Get-Metric $sameProcessMetrics.Content 'geoserver_tile_cache_writes_total'
    $sameProcessWriteErrors = Get-Metric $sameProcessMetrics.Content 'geoserver_tile_cache_write_errors_total'
    $sameProcessOccupancy = Get-Metric $sameProcessMetrics.Content 'geoserver_tile_cache_occupancy_bytes'
    if ($sameProcessWrites -ne 1 -or $sameProcessWriteErrors -ne 1 -or
        $sameProcessOccupancy -eq 0 -or $sameProcessOccupancy -gt $maxEntry) {
        throw 'same-process obstruction recovery metrics are inconsistent'
    }

    New-Item -ItemType Directory -Path $evidence -Force | Out-Null
    [ordered]@{
        schema_version = 1
        release_evidence = $false
        scenario = 'isolated-wmts-quota-eviction'
        http_request_count = [uint64]4
        cache_lookup_count = [uint64]($hits + $misses + $errors)
        hits = $hits
        misses = $misses
        errors = $errors
        writes = $writes
        evictions = $evictions
        quota_respected = $true
        integrity_preserved = $true
        retained_entry_count = [uint64]$entries.Count
        exhaustion_failed_closed = $true
        exhaustion_write_errors = $failureWriteErrors
        exhaustion_partial_entries = [uint64]0
        restart_recovered = $true
        recovery_writes = $recoveryWrites
        recovery_write_errors = $recoveryWriteErrors
        obstruction_failed_closed = $true
        obstruction_partial_entries = [uint64]0
        obstruction_write_errors = $obstructedWriteErrors
        same_process_recovered = $true
        same_process_writes = $sameProcessWrites
        same_process_write_errors = $sameProcessWriteErrors
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence 'summary.json') -Encoding utf8
    Write-Output 'TILE_CACHE_EVICTION_GATE=PASS'
    Write-Output 'TILE_CACHE_EVICTION_SCENARIO_COUNT=3'
} finally {
    $probeA = $null
    $probeB = $null
    Stop-OwnedCandidate $probe
    Stop-OwnedCandidate $candidate
    if (Test-Path -LiteralPath $cacheBase -PathType Container) {
        $resolvedCacheBase = (Resolve-Path -LiteralPath $cacheBase).Path
        if (-not $resolvedCacheBase.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase)) {
            throw 'refusing to clean cache outside the isolated temporary boundary'
        }
        Remove-Item -LiteralPath $resolvedCacheBase -Recurse -Force
    }
}

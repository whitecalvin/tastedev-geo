param(
    [ValidateRange(1024, 65535)][int]$Port = 18094,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$evidence = Join-Path $root 'target\fault-recovery\tile-cache-corruption'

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

function Get-MetricCounter([string]$Body, [string]$Name) {
    $match = [Regex]::Match($Body, "(?m)^$([Regex]::Escape($Name)) ([0-9]+)$")
    if (-not $match.Success) { throw "required metric is missing: $Name" }
    return [uint64]$match.Groups[1].Value
}

foreach ($name in 'GEOSERVER_DATA_DIR','POSTGIS_URL') {
    $value = Get-Setting $name
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$name is missing" }
    [Environment]::SetEnvironmentVariable($name, $value, 'Process')
}

& cargo build --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-server --quiet
if ($LASTEXITCODE -ne 0) { throw 'tile cache recovery build failed' }

$candidateBase = "http://127.0.0.1:$Port"
$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$cacheRoot = [IO.Path]::GetFullPath((Join-Path $temporaryBase ("geoserver-rs-corrupt-cache-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))))
$dataDirRoot = [IO.Path]::GetFullPath((Get-Setting 'GEOSERVER_DATA_DIR')).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$separator = [IO.Path]::DirectorySeparatorChar
if (-not $cacheRoot.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase) -or
    $cacheRoot.StartsWith("$dataDirRoot$separator", [StringComparison]::OrdinalIgnoreCase)) {
    throw 'temporary cache root is outside the isolated boundary'
}
New-Item -ItemType Directory -Path $cacheRoot | Out-Null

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
$start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $cacheRoot
$process = [Diagnostics.Process]::new()
$process.StartInfo = $start
if (-not $process.Start()) { throw 'candidate process start failed' }

try {
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $ready = $null
    do {
        if ($process.HasExited) { throw 'candidate exited during startup' }
        try {
            $ready = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$ready.StatusCode -eq 200) { break }
        } catch { }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($null -eq $ready -or [int]$ready.StatusCode -ne 200) { throw 'candidate readiness timeout' }

    $tileUri = "$candidateBase/gwc/service/wmts?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=nurc%3AImg_Sample&STYLE=raster&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0"
    $before = Invoke-WebRequest -Uri $tileUri -TimeoutSec 15 -SkipHttpErrorCheck
    if ([int]$before.StatusCode -ne 200) { throw 'initial tile request failed' }
    [byte[]]$beforeBytes = $before.Content

    $entries = @(Get-ChildItem -LiteralPath $cacheRoot -Recurse -File -Filter '*.tile')
    if ($entries.Count -ne 1) { throw 'isolated cache did not contain exactly one tile entry' }
    $entryPath = [IO.Path]::GetFullPath($entries[0].FullName)
    if (-not $entryPath.StartsWith("$cacheRoot$separator", [StringComparison]::OrdinalIgnoreCase)) {
        throw 'cache entry escaped the isolated root'
    }
    [IO.File]::WriteAllBytes($entryPath, [byte[]](0x00, 0x01, 0x02))

    $recoveryWatch = [Diagnostics.Stopwatch]::StartNew()
    $recovered = Invoke-WebRequest -Uri $tileUri -TimeoutSec 15 -SkipHttpErrorCheck
    $recoveryWatch.Stop()
    if ([int]$recovered.StatusCode -ne 200 -or $recoveryWatch.ElapsedTicks -le 0) {
        throw 'corrupt cache recovery request failed'
    }
    [byte[]]$recoveredBytes = $recovered.Content
    if (-not [Linq.Enumerable]::SequenceEqual($beforeBytes, $recoveredBytes)) {
        throw 'cache recovery changed the tile payload'
    }

    $hit = Invoke-WebRequest -Uri $tileUri -TimeoutSec 15 -SkipHttpErrorCheck
    if ([int]$hit.StatusCode -ne 200 -or -not [Linq.Enumerable]::SequenceEqual($beforeBytes, [byte[]]$hit.Content)) {
        throw 'repopulated cache did not return the original tile'
    }
    $metrics = Invoke-WebRequest -Uri "$candidateBase/metrics" -TimeoutSec 5 -SkipHttpErrorCheck
    if ([int]$metrics.StatusCode -ne 200) { throw 'candidate metrics request failed' }
    $hits = Get-MetricCounter $metrics.Content 'geoserver_tile_cache_hits_total'
    $misses = Get-MetricCounter $metrics.Content 'geoserver_tile_cache_misses_total'
    $errors = Get-MetricCounter $metrics.Content 'geoserver_tile_cache_errors_total'
    $writes = Get-MetricCounter $metrics.Content 'geoserver_tile_cache_writes_total'
    if ($hits -lt 1 -or $misses -lt 2 -or $errors -ne 0 -or $writes -ne 2) {
        throw "cache recovery counters are inconsistent (hits=$hits misses=$misses errors=$errors writes=$writes)"
    }

    [uint64]$recoveryMicroseconds = [Math]::Ceiling([double]$recoveryWatch.ElapsedTicks * 1000000.0 / [Diagnostics.Stopwatch]::Frequency)
    New-Item -ItemType Directory -Path $evidence -Force | Out-Null
    [ordered]@{
        schema_version = 1
        release_evidence = $false
        scenario = 'isolated-tile-cache-corruption'
        recovery_microseconds = $recoveryMicroseconds
        corruption_detected_as_miss = $true
        cache_repopulated = $true
        integrity_preserved = $true
        cache_errors = $errors
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence 'summary.json') -Encoding utf8
    Write-Output 'TILE_CACHE_CORRUPTION_RECOVERY_GATE=PASS'
    Write-Output 'TILE_CACHE_CORRUPTION_SCENARIO_COUNT=1'
} finally {
    $beforeBytes = $null
    $recoveredBytes = $null
    if (-not $process.HasExited) { Stop-Process -Id $process.Id -Force }
    if (Test-Path -LiteralPath $cacheRoot -PathType Container) {
        $resolvedCacheRoot = (Resolve-Path -LiteralPath $cacheRoot).Path
        if (-not $resolvedCacheRoot.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase)) {
            throw 'refusing to clean cache outside the isolated temporary boundary'
        }
        Remove-Item -LiteralPath $resolvedCacheRoot -Recurse -Force
    }
}

param(
    [ValidateRange(1, 1000000)][int]$Requests = 200,
    [ValidateRange(1, 256)][int]$Concurrency = 8,
    [ValidateRange(1024, 65535)][int]$Port = 18086,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
if ($Concurrency -gt $Requests) { throw 'Concurrency cannot exceed Requests' }
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$evidence = Join-Path $root 'target\performance-smoke'

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                return $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

function Get-NearestRank([object[]]$Values, [double]$Percentile) {
    if ($Values.Count -eq 0) { throw 'performance sample is empty' }
    [uint64[]]$sorted = @($Values | ForEach-Object { [uint64]$_ } | Sort-Object)
    $rank = [Math]::Ceiling($Percentile * $sorted.Count)
    $index = [Math]::Max(0, [Math]::Min($sorted.Count - 1, $rank - 1))
    return [uint64]$sorted[$index]
}

function New-NonSecretSummary([object]$Report) {
    if ([uint64]$Report.duration_microseconds -eq 0) { throw 'performance duration is zero' }
    if ($Report.latency_microseconds.Count -ne $Requests -or
        $Report.time_to_first_byte_microseconds.Count -ne $Requests -or
        $Report.response_bytes.Count -ne $Requests) {
        throw 'performance smoke result cardinality mismatch'
    }
    if ([int]$Report.error_count -ne 0) { throw 'performance smoke observed request errors' }
    [uint64]$totalBytes = 0
    foreach ($count in $Report.response_bytes) { $totalBytes += [uint64]$count }
    $durationSeconds = [double]$Report.duration_microseconds / 1000000.0
    return [ordered]@{
        error_count = [int]$Report.error_count
        duration_microseconds = [uint64]$Report.duration_microseconds
        latency_p50_microseconds = Get-NearestRank @($Report.latency_microseconds) 0.50
        latency_p95_microseconds = Get-NearestRank @($Report.latency_microseconds) 0.95
        latency_p99_microseconds = Get-NearestRank @($Report.latency_microseconds) 0.99
        time_to_first_byte_p50_microseconds = Get-NearestRank @($Report.time_to_first_byte_microseconds) 0.50
        time_to_first_byte_p95_microseconds = Get-NearestRank @($Report.time_to_first_byte_microseconds) 0.95
        time_to_first_byte_p99_microseconds = Get-NearestRank @($Report.time_to_first_byte_microseconds) 0.99
        total_response_bytes = $totalBytes
        requests_per_second = [Math]::Round($Requests / $durationSeconds, 3)
        response_bytes_per_second = [Math]::Round($totalBytes / $durationSeconds, 3)
    }
}

function Get-MetricCounter([string]$Body, [string]$Name) {
    $match = [Regex]::Match($Body, "(?m)^$([Regex]::Escape($Name)) ([0-9]+)$")
    if (-not $match.Success) { throw "required metric is missing: $Name" }
    return [uint64]$match.Groups[1].Value
}

foreach ($name in 'REFERENCE_URL','GEOSERVER_DATA_DIR','POSTGIS_URL') {
    $value = Get-Setting $name
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$name is missing" }
    [Environment]::SetEnvironmentVariable($name, $value, 'Process')
}

& cargo build --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-server -p tastegeo-compat-tests --quiet
if ($LASTEXITCODE -ne 0) { throw 'performance smoke build failed' }

$candidateBase = "http://127.0.0.1:$Port"
$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
$cacheRoot = [IO.Path]::GetFullPath((Join-Path $temporaryBase ("geoserver-rs-performance-cache-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))))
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
$startupWatch = [Diagnostics.Stopwatch]::StartNew()
if (-not $process.Start()) { throw 'candidate process start failed' }

try {
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    do {
        if ($process.HasExited) { throw 'candidate exited during startup' }
        try {
            $ready = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$ready.StatusCode -eq 200) { break }
        } catch { }
        Start-Sleep -Milliseconds 200
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($null -eq $ready -or [int]$ready.StatusCode -ne 200) { throw 'candidate readiness timeout' }
    $startupWatch.Stop()

    New-Item -ItemType Directory -Path $evidence -Force | Out-Null
    $sampler = Join-Path $rust 'target\debug\http-load-sampler.exe'
    $process.Refresh()
    $rssStart = [uint64]$process.WorkingSet64
    $cpuStartMilliseconds = [double]$process.TotalProcessorTime.TotalMilliseconds
    [uint64]$candidateMeasuredMicroseconds = 0
    $workloads = @(
        [ordered]@{
            name = 'WMS-1.3.0-GetMap-raster'
            path = '/wms'
            query = 'SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=nurc%3AImg_Sample&STYLES=raster&CRS=EPSG%3A3857&BBOX=-20037508.342789244%2C-20037508.342789244%2C20037508.342789244%2C20037508.342789244&WIDTH=256&HEIGHT=256&FORMAT=image%2Fpng&TRANSPARENT=TRUE'
        },
        [ordered]@{
            name = 'WFS-2.0.0-GetFeature-GeoJSON'
            path = '/wfs'
            query = 'SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=sf%3Aroads&COUNT=3&OUTPUTFORMAT=application%2Fjson'
        },
        [ordered]@{
            name = 'WMTS-1.0.0-GetTile-raster'
            path = '/gwc/service/wmts'
            query = 'SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=nurc%3AImg_Sample&STYLE=raster&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0'
        },
        [ordered]@{
            name = 'WCS-2.0.1-GetCoverage-GeoTIFF'
            path = '/wcs'
            query = 'SERVICE=WCS&REQUEST=GetCoverage&VERSION=2.0.1&COVERAGEID=nurc__Img_Sample&FORMAT=image%2Ftiff%3Bapplication%3Dgeotiff&SCALEFACTOR=0.5'
        }
    )
    $workloadSummaries = @()
    foreach ($workload in $workloads) {
        $safeName = $workload.name -replace '[^A-Za-z0-9.-]', '-'
        $reference = [UriBuilder]::new([Uri](Get-Setting 'REFERENCE_URL'))
        $reference.Path = $reference.Path.TrimEnd('/') + $workload.path
        $reference.Query = $workload.query
        $candidate = [UriBuilder]::new([Uri]$candidateBase)
        $candidate.Path = $workload.path
        $candidate.Query = $workload.query
        $referencePath = Join-Path $evidence ("reference-$safeName.json")
        $candidatePath = Join-Path $evidence ("candidate-$safeName.json")

        & $sampler --endpoint $reference.Uri.AbsoluteUri --requests $Requests --concurrency $Concurrency | Set-Content -LiteralPath $referencePath -Encoding utf8
        if ($LASTEXITCODE -ne 0) { throw "reference performance smoke failed: $($workload.name)" }
        & $sampler --endpoint $candidate.Uri.AbsoluteUri --requests $Requests --concurrency $Concurrency | Set-Content -LiteralPath $candidatePath -Encoding utf8
        if ($LASTEXITCODE -ne 0) { throw "candidate performance smoke failed: $($workload.name)" }

        $referenceReport = Get-Content -LiteralPath $referencePath -Raw | ConvertFrom-Json
        $candidateReport = Get-Content -LiteralPath $candidatePath -Raw | ConvertFrom-Json
        $candidateMeasuredMicroseconds += [uint64]$candidateReport.duration_microseconds
        $workloadSummaries += [ordered]@{
            workload = $workload.name
            reference = New-NonSecretSummary $referenceReport
            candidate = New-NonSecretSummary $candidateReport
        }
    }
    $process.Refresh()
    $rssEnd = [uint64]$process.WorkingSet64
    $rssPeak = [uint64]$process.PeakWorkingSet64
    $cpuEndMilliseconds = [double]$process.TotalProcessorTime.TotalMilliseconds
    $cpuConsumedMilliseconds = [Math]::Max(0.0, $cpuEndMilliseconds - $cpuStartMilliseconds)
    $logicalProcessors = [Environment]::ProcessorCount
    if ($startupWatch.ElapsedMilliseconds -le 0 -or $rssStart -eq 0 -or $rssEnd -eq 0 -or
        $rssPeak -lt $rssStart -or $rssPeak -lt $rssEnd -or $candidateMeasuredMicroseconds -eq 0 -or
        $logicalProcessors -le 0) {
        throw 'candidate startup or RSS observation is inconsistent'
    }
    $candidateCpuPercent = $cpuConsumedMilliseconds / ([double]$candidateMeasuredMicroseconds / 1000.0) / $logicalProcessors * 100.0
    if ([double]::IsNaN($candidateCpuPercent) -or [double]::IsInfinity($candidateCpuPercent) -or
        $candidateCpuPercent -lt 0.0) {
        throw 'candidate CPU observation is inconsistent'
    }
    $metricsResponse = Invoke-WebRequest -Uri "$candidateBase/metrics" -TimeoutSec 5 -SkipHttpErrorCheck
    if ([int]$metricsResponse.StatusCode -ne 200) { throw 'candidate metrics request failed' }
    $cacheHits = Get-MetricCounter $metricsResponse.Content 'geoserver_tile_cache_hits_total'
    $cacheMisses = Get-MetricCounter $metricsResponse.Content 'geoserver_tile_cache_misses_total'
    $cacheErrors = Get-MetricCounter $metricsResponse.Content 'geoserver_tile_cache_errors_total'
    $cacheWrites = Get-MetricCounter $metricsResponse.Content 'geoserver_tile_cache_writes_total'
    if ($cacheHits -eq 0 -or $cacheMisses -eq 0 -or $cacheWrites -ne 1 -or $cacheErrors -ne 0) {
        throw 'candidate tile cache outcome metrics are inconsistent'
    }

    $summary = [ordered]@{
        schema_version = 6
        release_evidence = $false
        request_count_per_workload = $Requests
        workload_count = $workloads.Count
        total_requests_per_server = $Requests * $workloads.Count
        concurrency = $Concurrency
        workloads = $workloadSummaries
        candidate_startup_milliseconds = [uint64]$startupWatch.ElapsedMilliseconds
        candidate_rss_idle_bytes = $rssStart
        candidate_rss_end_bytes = $rssEnd
        candidate_rss_peak_bytes = $rssPeak
        candidate_rss_growth_bytes = [uint64]([Math]::Max(0, [int64]$rssEnd - [int64]$rssStart))
        candidate_sample_duration_microseconds = $candidateMeasuredMicroseconds
        candidate_cpu_consumed_milliseconds = [Math]::Round($cpuConsumedMilliseconds, 3)
        candidate_cpu_normalized_percent = [Math]::Round($candidateCpuPercent, 3)
        logical_processor_count = $logicalProcessors
        candidate_tile_cache = [ordered]@{
            hits = $cacheHits
            misses = $cacheMisses
            errors = $cacheErrors
            writes = $cacheWrites
        }
    }
    $summary | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $evidence 'summary.json') -Encoding utf8
    Write-Output 'PERFORMANCE_SMOKE_GATE=PASS'
    Write-Output "PERFORMANCE_SMOKE_WORKLOAD_COUNT=$($workloads.Count)"
    Write-Output "PERFORMANCE_SMOKE_REQUESTS_PER_WORKLOAD=$Requests"
    Write-Output "PERFORMANCE_SMOKE_TOTAL_REQUESTS_PER_SERVER=$($Requests * $workloads.Count)"
    Write-Output "PERFORMANCE_SMOKE_CONCURRENCY=$Concurrency"
} finally {
    if (-not $process.HasExited) { Stop-Process -Id $process.Id }
    if (Test-Path -LiteralPath $cacheRoot -PathType Container) {
        $resolvedCacheRoot = (Resolve-Path -LiteralPath $cacheRoot).Path
        if (-not $resolvedCacheRoot.StartsWith("$temporaryBase$separator", [StringComparison]::OrdinalIgnoreCase)) {
            throw 'refusing to clean cache outside the isolated temporary boundary'
        }
        Remove-Item -LiteralPath $resolvedCacheRoot -Recurse -Force
    }
}

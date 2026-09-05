param(
    [ValidateSet('WmsOnly', 'WcsOnly', 'Mixed')][string]$Mode = 'WcsOnly',
    [ValidateRange(1, 100000)][int]$Iterations = 10000,
    [ValidateRange(1, 120)][int]$TimeoutSeconds = 30,
    [ValidateRange(0, 60000)][int]$PacingMilliseconds = 0,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$evidenceRoot = Join-Path $root 'target\wcs-qualification'

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [Regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and
                (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                    ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                return $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

function Get-Digest([byte[]]$Bytes) {
    return 'sha256:' + [Convert]::ToHexString(
        [Security.Cryptography.SHA256]::HashData($Bytes)).ToLowerInvariant()
}

function Write-AtomicJson([string]$Path, [object]$Value) {
    $temporary = "$Path.tmp"
    $Value | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $temporary -Encoding UTF8
    Move-Item -LiteralPath $temporary -Destination $Path -Force
}

$referenceBase = Get-Setting 'REFERENCE_URL'
if ([string]::IsNullOrWhiteSpace($referenceBase)) { throw 'REFERENCE_URL is missing' }

$allWorkloads = @(
    [ordered]@{ name = 'WMS-GetMap'; path = '/wms'; query = 'SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=nurc%3AImg_Sample&STYLES=raster&CRS=EPSG%3A3857&BBOX=-20037508.342789244%2C-20037508.342789244%2C20037508.342789244%2C20037508.342789244&WIDTH=256&HEIGHT=256&FORMAT=image%2Fpng&TRANSPARENT=TRUE'; media = 'image/png' },
    [ordered]@{ name = 'WFS-GetFeature'; path = '/wfs'; query = 'SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=sf%3Aroads&COUNT=3&OUTPUTFORMAT=application%2Fjson'; media = 'application/json' },
    [ordered]@{ name = 'WMTS-GetTile'; path = '/gwc/service/wmts'; query = 'SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=nurc%3AImg_Sample&STYLE=raster&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0'; media = 'image/png' },
    [ordered]@{ name = 'WCS-GetCoverage'; path = '/wcs'; query = 'SERVICE=WCS&REQUEST=GetCoverage&VERSION=2.0.1&COVERAGEID=nurc__Img_Sample&FORMAT=image%2Ftiff%3Bapplication%3Dgeotiff&SCALEFACTOR=0.5'; media = 'image/tiff' }
)
$workloads = switch ($Mode) {
    'WmsOnly' { @($allWorkloads[0]) }
    'WcsOnly' { @($allWorkloads[-1]) }
    default { $allWorkloads }
}
$stats = [ordered]@{}
foreach ($workload in $workloads) {
    $stats[$workload.name] = [ordered]@{
        request_count = [uint64]0
        error_count = [uint64]0
        response_bytes = [uint64]0
        last_error_kind = $null
        last_error_status = $null
        last_error_media = $null
        last_error_body_sha256 = $null
    }
}

New-Item -ItemType Directory -Path $evidenceRoot -Force | Out-Null
$startedAt = [DateTimeOffset]::UtcNow
$timer = [Diagnostics.Stopwatch]::StartNew()
$client = [Net.Http.HttpClient]::new()
$client.Timeout = [TimeSpan]::FromSeconds($TimeoutSeconds)
[uint64]$requestCount = 0
[uint64]$errorCount = 0

try {
    :outer for ($iteration = 1; $iteration -le $Iterations; $iteration++) {
        foreach ($workload in $workloads) {
            $row = $stats[$workload.name]
            $row.request_count++
            $requestCount++
            $response = $null
            try {
                $uri = $referenceBase.TrimEnd('/') + $workload.path + '?' + $workload.query
                $response = $client.GetAsync($uri).GetAwaiter().GetResult()
                $bytes = $response.Content.ReadAsByteArrayAsync().GetAwaiter().GetResult()
                $row.response_bytes += [uint64]$bytes.Length
                $media = if ($null -eq $response.Content.Headers.ContentType) {
                    'missing'
                } else {
                    ([string]$response.Content.Headers.ContentType.MediaType).ToLowerInvariant()
                }
                if (-not $response.IsSuccessStatusCode -or $media -ne $workload.media) {
                    $row.error_count++
                    $errorCount++
                    $row.last_error_kind = if (-not $response.IsSuccessStatusCode) { 'status' } else { 'media' }
                    $row.last_error_status = [int]$response.StatusCode
                    $row.last_error_media = $media
                    $row.last_error_body_sha256 = Get-Digest $bytes
                    break outer
                }
            } catch {
                $row.error_count++
                $errorCount++
                $row.last_error_kind = 'transport'
                break outer
            } finally {
                if ($null -ne $response) { $response.Dispose() }
            }
            if ($PacingMilliseconds -gt 0) { Start-Sleep -Milliseconds $PacingMilliseconds }
        }
        if ($iteration % 1000 -eq 0) {
            [ordered]@{
                progress_iterations = $iteration
                request_count = $requestCount
                error_count = $errorCount
                elapsed_seconds = [Math]::Round($timer.Elapsed.TotalSeconds, 1)
            } | ConvertTo-Json -Compress | Write-Output
        }
    }
} finally {
    $client.Dispose()
}

$workloadCount = if ($Mode -eq 'Mixed') { $allWorkloads.Count } else { 1 }
$completed = $errorCount -eq 0 -and
    $requestCount -eq [uint64]($Iterations * $workloadCount)
$result = [ordered]@{
    schema_version = 1
    mode = $Mode
    requested_iterations = $Iterations
    completed = $completed
    started_at_utc = $startedAt.ToString('o')
    completed_at_utc = [DateTimeOffset]::UtcNow.ToString('o')
    elapsed_seconds = [Math]::Round($timer.Elapsed.TotalSeconds, 3)
    request_count = $requestCount
    error_count = $errorCount
    workloads = @($stats.Values)
}
$fileName = '{0}-{1}.json' -f $startedAt.ToString('yyyyMMddTHHmmssZ'), $Mode.ToLowerInvariant()
Write-AtomicJson (Join-Path $evidenceRoot $fileName) $result

[ordered]@{
    mode = $Mode
    completed = $completed
    request_count = $requestCount
    error_count = $errorCount
    elapsed_seconds = [Math]::Round($timer.Elapsed.TotalSeconds, 1)
} | ConvertTo-Json -Compress | Write-Output
if (-not $completed) { exit 1 }

param(
    [ValidateRange(1, 20)][int]$ReloadCount = 3,
    [ValidateRange(1, 32)][int]$Workers = 8,
    [ValidateRange(1, 1000)][int]$RequestsPerWorker = 40,
    [ValidateRange(1024, 65535)][int]$Port = 18098,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$evidence = Join-Path $root 'target\fault-recovery\reload-under-load'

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

function Get-NearestRank([uint64[]]$Values, [double]$Percentile) {
    [uint64[]]$sorted = @($Values | Sort-Object)
    $rank = [Math]::Ceiling($Percentile * $sorted.Count)
    return [uint64]$sorted[[Math]::Max(0, [Math]::Min($sorted.Count - 1, $rank - 1))]
}

foreach ($name in 'GEOSERVER_DATA_DIR','POSTGIS_URL') {
    $value = Get-Setting $name
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$name is missing" }
    [Environment]::SetEnvironmentVariable($name, $value, 'Process')
}

& cargo build --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-server --quiet
if ($LASTEXITCODE -ne 0) { throw 'reload-under-load build failed' }

$candidateBase = "http://127.0.0.1:$Port"
$readerCredential = [Guid]::NewGuid().ToString('N') + [Guid]::NewGuid().ToString('N')
$adminCredential = [Guid]::NewGuid().ToString('N') + [Guid]::NewGuid().ToString('N')
$start = [Diagnostics.ProcessStartInfo]::new()
Reset-OwnedCandidateEnvironment $start
$start.FileName = Join-Path $rust 'target\debug\tastegeo-server.exe'
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$Port"
$start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$candidateBase/ows"
$start.Environment['GEOSERVER_RS_BEARER_TOKEN'] = $readerCredential
$start.Environment['GEOSERVER_RS_ADMIN_BEARER_TOKEN'] = $adminCredential
$process = [Diagnostics.Process]::new()
$process.StartInfo = $start
if (-not $process.Start()) { throw 'candidate process start failed' }
$jobs = @()

try {
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($process.HasExited) { throw 'candidate exited during startup' }
        try {
            $response = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -eq 200) { $ready = $true; break }
        } catch { }
        Start-Sleep -Milliseconds 100
    }
    if (-not $ready) { throw 'candidate readiness timeout' }

    $readerUri = "$candidateBase/wms?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=nurc%3AImg_Sample&STYLES=raster&CRS=EPSG%3A3857&BBOX=-20037508.342789244%2C-20037508.342789244%2C20037508.342789244%2C20037508.342789244&WIDTH=256&HEIGHT=256&FORMAT=image%2Fpng&TRANSPARENT=TRUE"
    $startAt = [DateTime]::UtcNow.AddMilliseconds(750)
    for ($worker = 0; $worker -lt $Workers; $worker++) {
        $jobs += Start-ThreadJob -ArgumentList $readerUri,$readerCredential,$RequestsPerWorker,$startAt -ScriptBlock {
            param($Uri,$Credential,$Count,$StartAt)
            while ([DateTime]::UtcNow -lt $StartAt) { Start-Sleep -Milliseconds 10 }
            [uint64]$started = [Diagnostics.Stopwatch]::GetTimestamp()
            [int]$errors = 0
            for ($index = 0; $index -lt $Count; $index++) {
                try {
                    $response = Invoke-WebRequest -Uri $Uri -Headers @{ Authorization = "Bearer $Credential" } -TimeoutSec 20 -SkipHttpErrorCheck
                    if ([int]$response.StatusCode -ne 200 -or ([byte[]]$response.Content).Length -eq 0) { $errors++ }
                } catch { $errors++ }
            }
            [uint64]$finished = [Diagnostics.Stopwatch]::GetTimestamp()
            [pscustomobject][ordered]@{ request_count = $Count; error_count = $errors; started_ticks = $started; finished_ticks = $finished }
            $Credential = $null
        }
    }

    while ([DateTime]::UtcNow -lt $startAt) { Start-Sleep -Milliseconds 10 }
    $adminHeaders = @{ Authorization = "Bearer $adminCredential" }
    [uint64[]]$reloadDurations = @()
    $reloadIntervals = @()
    [uint64]$previousGeneration = 0
    for ($index = 0; $index -lt $ReloadCount; $index++) {
        [uint64]$intervalStart = [Diagnostics.Stopwatch]::GetTimestamp()
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $reload = Invoke-WebRequest -Uri "$candidateBase/admin/reload" -Method Post -Headers $adminHeaders -ContentType 'application/json' -Body '' -TimeoutSec 30 -SkipHttpErrorCheck
        $watch.Stop()
        [uint64]$intervalEnd = [Diagnostics.Stopwatch]::GetTimestamp()
        if ([int]$reload.StatusCode -ne 200) { throw 'reload request failed under load' }
        [uint64]$generation = ($reload.Content | ConvertFrom-Json).generation
        if ($generation -ne $previousGeneration + 1) { throw 'reload generation did not advance exactly once under load' }
        $previousGeneration = $generation
        $reloadDurations += [uint64][Math]::Ceiling([double]$watch.ElapsedTicks * 1000000.0 / [Diagnostics.Stopwatch]::Frequency)
        $reloadIntervals += [ordered]@{ started = $intervalStart; finished = $intervalEnd }
    }

    Wait-Job -Job $jobs -Timeout 120 | Out-Null
    if (@($jobs | Where-Object State -ne 'Completed').Count -ne 0) { throw 'reader load workers did not complete' }
    $workerResults = @($jobs | Receive-Job)
    [int]$totalRequests = ($workerResults | Measure-Object -Property request_count -Sum).Sum
    [int]$totalErrors = ($workerResults | Measure-Object -Property error_count -Sum).Sum
    if ($totalRequests -ne $Workers * $RequestsPerWorker -or $totalErrors -ne 0) {
        throw "reader load observed errors or inconsistent cardinality (requests=$totalRequests errors=$totalErrors)"
    }
    [uint64]$loadStart = ($workerResults | Measure-Object -Property started_ticks -Minimum).Minimum
    [uint64]$loadEnd = ($workerResults | Measure-Object -Property finished_ticks -Maximum).Maximum
    foreach ($interval in $reloadIntervals) {
        if ([uint64]$interval.started -gt $loadEnd -or [uint64]$interval.finished -lt $loadStart) {
            throw 'reload did not overlap the observed reader load window'
        }
    }
    $probe = Invoke-WebRequest -Uri "$candidateBase/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0" -Headers @{ Authorization = "Bearer $readerCredential" } -TimeoutSec 10 -SkipHttpErrorCheck
    if ([int]$probe.StatusCode -ne 200) { throw 'post-load reader continuity failed' }

    New-Item -ItemType Directory -Path $evidence -Force | Out-Null
    [ordered]@{
        schema_version = 1
        release_evidence = $false
        scenario = 'candidate-atomic-reload-under-read-load'
        worker_count = $Workers
        total_read_requests = $totalRequests
        read_error_count = $totalErrors
        reload_count = $ReloadCount
        reload_microseconds = $reloadDurations
        reload_p50_microseconds = Get-NearestRank $reloadDurations 0.50
        reload_p95_microseconds = Get-NearestRank $reloadDurations 0.95
        reload_p99_microseconds = Get-NearestRank $reloadDurations 0.99
        final_generation = $previousGeneration
        every_reload_overlapped_load = $true
        post_load_read_continuity = $true
    } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $evidence 'summary.json') -Encoding utf8
    Write-Output 'RELOAD_UNDER_LOAD_GATE=PASS'
    Write-Output "RELOAD_UNDER_LOAD_READ_COUNT=$totalRequests"
    Write-Output "RELOAD_UNDER_LOAD_RELOAD_COUNT=$ReloadCount"
} finally {
    $readerCredential = $null
    $adminCredential = $null
    $adminHeaders = $null
    foreach ($job in $jobs) {
        if ($job.State -eq 'Running') { Stop-Job -Job $job }
        Remove-Job -Job $job -Force
    }
    if (-not $process.HasExited) { Stop-Process -Id $process.Id -Force }
}

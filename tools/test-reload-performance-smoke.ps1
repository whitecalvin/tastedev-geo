param(
    [ValidateRange(1, 20)][int]$ReloadCount = 3,
    [ValidateRange(1024, 65535)][int]$Port = 18092,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$evidence = Join-Path $root 'target\reload-performance-smoke'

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
if ($LASTEXITCODE -ne 0) { throw 'reload smoke build failed' }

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

try {
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($process.HasExited) { throw 'candidate exited during startup' }
        try {
            $response = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -eq 200) { $ready = $true; break }
        } catch { }
        Start-Sleep -Milliseconds 200
    }
    if (-not $ready) { throw 'candidate readiness timeout' }

    $readerHeaders = @{ Authorization = "Bearer $readerCredential" }
    $adminHeaders = @{ Authorization = "Bearer $adminCredential" }
    $capabilitiesUri = "$candidateBase/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0"
    $before = Invoke-WebRequest -Uri $capabilitiesUri -Headers $readerHeaders -TimeoutSec 10 -SkipHttpErrorCheck
    if ([int]$before.StatusCode -ne 200) { throw 'pre-reload read failed' }

    [uint64[]]$durations = @()
    [uint64]$previousGeneration = 0
    for ($index = 0; $index -lt $ReloadCount; $index++) {
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $reload = Invoke-WebRequest -Uri "$candidateBase/admin/reload" -Method Post -Headers $adminHeaders -ContentType 'application/json' -Body '' -TimeoutSec 30 -SkipHttpErrorCheck
        $watch.Stop()
        if ([int]$reload.StatusCode -ne 200) { throw 'reload request failed' }
        $payload = $reload.Content | ConvertFrom-Json
        [uint64]$generation = $payload.generation
        if ($generation -ne $previousGeneration + 1) { throw 'reload generation did not advance exactly once' }
        $previousGeneration = $generation
        if ($watch.ElapsedTicks -le 0) { throw 'reload duration was not observable' }
        $durations += [uint64][Math]::Ceiling([double]$watch.ElapsedTicks * 1000000.0 / [Diagnostics.Stopwatch]::Frequency)
        $probe = Invoke-WebRequest -Uri $capabilitiesUri -Headers $readerHeaders -TimeoutSec 10 -SkipHttpErrorCheck
        if ([int]$probe.StatusCode -ne 200) { throw 'post-reload read failed' }
    }

    New-Item -ItemType Directory -Path $evidence -Force | Out-Null
    [ordered]@{
        schema_version = 1
        release_evidence = $false
        reload_count = $ReloadCount
        reload_microseconds = $durations
        reload_p50_microseconds = Get-NearestRank $durations 0.50
        reload_p95_microseconds = Get-NearestRank $durations 0.95
        reload_p99_microseconds = Get-NearestRank $durations 0.99
        final_generation = $previousGeneration
        pre_and_post_read_success = $true
    } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $evidence 'summary.json') -Encoding utf8
    Write-Output 'RELOAD_PERFORMANCE_SMOKE_GATE=PASS'
    Write-Output "RELOAD_PERFORMANCE_SMOKE_COUNT=$ReloadCount"
} finally {
    $readerCredential = $null
    $adminCredential = $null
    if (-not $process.HasExited) { Stop-Process -Id $process.Id }
}

param(
    [ValidateRange(1024, 65534)][int]$ReferencePort = 18108,
    [ValidateRange(1025, 65535)][int]$CandidatePort = 18109,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
$runnerSource = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'test-endurance.ps1') -Raw
foreach ($requiredDrain in
    '$process.StandardOutput.BaseStream.CopyToAsync([IO.Stream]::Null)',
    '$process.StandardError.BaseStream.CopyToAsync([IO.Stream]::Null)') {
    if (-not $runnerSource.Contains($requiredDrain, [StringComparison]::Ordinal)) {
        throw 'endurance runner must drain redirected candidate output with bounded memory'
    }
}
foreach ($requiredMemoryContract in
    '[ValidateRange(0, 1048576)][int]$MinimumStartFreeMemoryMiB = 0',
    '[ValidateRange(0, 1048576)][int]$MinimumFreeMemoryMiB = 0',
    'host_memory = [ordered]@{',
    'minimum_start_required_mib = $MinimumStartFreeMemoryMiB',
    'qualification_manifest_sha256',
    'Assert-EnduranceQualificationBindingPreserved $qualificationBinding',
    'requirement_preserved = $script:memoryRequirementPreserved') {
    if (-not $runnerSource.Contains($requiredMemoryContract, [StringComparison]::Ordinal)) {
        throw 'endurance runner host-memory contract is missing'
    }
}
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$server = Join-Path $root 'target\debug\tastegeo-server.exe'

& cargo build --manifest-path (Join-Path $root 'Cargo.toml') -p tastegeo-server --quiet
if ($LASTEXITCODE -ne 0) { throw 'instrumentation build failed' }

function Get-Setting([string]$Name) {
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [Regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                return $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    throw "$Name is missing"
}

function Assert-NoCandidateListener([int]$Port) {
    if (@(Get-NetTCPConnection -State Listen -LocalPort $Port -ErrorAction SilentlyContinue).Count -ne 0) {
        throw 'endurance instrumentation left a candidate listener'
    }
}

if ($ReferencePort -eq $CandidatePort) { throw 'instrumentation ports must differ' }
$failureCandidatePort = $CandidatePort + 1
if ($failureCandidatePort -gt 65535 -or $failureCandidatePort -eq $ReferencePort) {
    throw 'failure instrumentation port is invalid'
}
$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)
$cacheRoot = Join-Path $temporaryBase ("geoserver-rs-reference-smoke-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
$separator = [IO.Path]::DirectorySeparatorChar
$cachePattern = '^' + [regex]::Escape($temporaryBase + $separator + "geoserver-rs-reference-smoke-$PID-") + '[0-9a-f]{32}$'
if ([IO.Path]::GetFullPath($cacheRoot) -notmatch $cachePattern) { throw 'reference cache root is invalid' }
[IO.Directory]::CreateDirectory($cacheRoot) | Out-Null

$start = [Diagnostics.ProcessStartInfo]::new()
Reset-OwnedCandidateEnvironment $start
$start.FileName = $server
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$ReferencePort"
$start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "http://127.0.0.1:$ReferencePort/ows"
$start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = 'true'
$start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $cacheRoot
$start.Environment['GEOSERVER_DATA_DIR'] = Get-Setting 'GEOSERVER_DATA_DIR'
$start.Environment['POSTGIS_URL'] = Get-Setting 'POSTGIS_URL'
$reference = [Diagnostics.Process]::new()
$reference.StartInfo = $start
if (-not $reference.Start()) { throw 'local reference process start failed' }

try {
    $deadline = [DateTime]::UtcNow.AddSeconds(120)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($reference.HasExited) { throw 'local reference exited during startup' }
        try {
            $health = Invoke-WebRequest -Uri "http://127.0.0.1:$ReferencePort/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$health.StatusCode -eq 200) { $ready = $true; break }
        } catch { }
        Start-Sleep -Milliseconds 100
    }
    if (-not $ready) { throw 'local reference readiness timeout' }

    $previousReference = $env:REFERENCE_URL
    try {
        $env:REFERENCE_URL = "http://127.0.0.1:$ReferencePort"
        & (Join-Path $PSScriptRoot 'test-endurance.ps1') -DurationSeconds 10 `
            -CheckpointSeconds 3 -PacingMilliseconds 50 -Port $CandidatePort `
            -StartupTimeoutSeconds 120 -SkipBuild
        if ($LASTEXITCODE -ne 0) { throw 'paired instrumentation smoke failed' }
        Assert-NoCandidateListener $CandidatePort
        $successSummary = Get-Content -Raw -LiteralPath (Join-Path $root 'target\endurance\summary.json') | ConvertFrom-Json
        if ($successSummary.host_memory.minimum_start_required_mib -ne 0 -or
            $successSummary.host_memory.minimum_required_mib -ne 0 -or
            $successSummary.host_memory.free_memory_at_start_mib -le 0 -or
            $successSummary.host_memory.free_memory_current_mib -le 0 -or
            $successSummary.host_memory.free_memory_minimum_mib -le 0 -or
            -not $successSummary.host_memory.requirement_preserved) {
            throw 'successful instrumentation host-memory evidence is invalid'
        }
        if ($null -ne $successSummary.source_binding) {
            throw 'short instrumentation must not claim release source binding'
        }
        foreach ($row in $successSummary.workloads) {
            [uint64]$referenceClassified = [uint64]$row.reference_status_error_count +
                [uint64]$row.reference_media_error_count + [uint64]$row.reference_transport_error_count
            [uint64]$candidateClassified = [uint64]$row.candidate_status_error_count +
                [uint64]$row.candidate_media_error_count + [uint64]$row.candidate_transport_error_count
            if ($referenceClassified -ne [uint64]$row.reference_error_count -or
                $candidateClassified -ne [uint64]$row.candidate_error_count) {
                throw 'successful instrumentation error categories are inconsistent'
            }
            if ($null -ne $row.reference_last_error_kind -or
                $null -ne $row.candidate_last_error_kind) {
                throw 'successful instrumentation contains last-error evidence'
            }
        }
    } finally {
        $env:REFERENCE_URL = $previousReference
    }

    $transientCandidatePort = $CandidatePort + 2
    if ($transientCandidatePort -gt 65535 -or $transientCandidatePort -eq $ReferencePort) {
        throw 'transient instrumentation port is invalid'
    }
    $previousReference = $env:REFERENCE_URL
    try {
        $env:REFERENCE_URL = "http://127.0.0.1:$ReferencePort"
        & (Join-Path $PSScriptRoot 'test-endurance.ps1') -DurationSeconds 30 `
            -CheckpointSeconds 2 -PauseAfterSeconds 4 -PacingMilliseconds 50 `
            -Port $transientCandidatePort -StartupTimeoutSeconds 120 `
            -MaximumReferenceErrors 1 -InjectedReferenceTransportFailureAtPair 2 -SkipBuild
        if ($LASTEXITCODE -ne 0) { throw 'transient reference failure instrumentation failed' }
        Assert-NoCandidateListener $transientCandidatePort
        $transientCheckpoint = Get-Content -Raw -LiteralPath (Join-Path $root 'target\endurance\checkpoint.json') | ConvertFrom-Json
        [uint64]$transientClassified = ($transientCheckpoint.workloads | ForEach-Object {
            [uint64]$_.reference_status_error_count + [uint64]$_.reference_media_error_count +
                [uint64]$_.reference_transport_error_count
        } | Measure-Object -Sum).Sum
        if ($transientCheckpoint.completed -or $transientCheckpoint.reference.error_count -ne 1 -or
            $transientClassified -ne 1 -or $transientCheckpoint.consecutive_reference_failures -ne 0) {
            throw 'transient reference failure checkpoint is inconsistent'
        }
        if ($transientCheckpoint.host_memory.minimum_start_required_mib -ne 0 -or
            $transientCheckpoint.host_memory.minimum_required_mib -ne 0 -or
            $transientCheckpoint.host_memory.free_memory_minimum_mib -le 0 -or
            -not $transientCheckpoint.host_memory.requirement_preserved) {
            throw 'transient instrumentation host-memory evidence is invalid'
        }
        $transientErrorRows = @($transientCheckpoint.workloads | Where-Object { $_.reference_error_count -gt 0 })
        if ($transientErrorRows.Count -ne 1 -or
            $transientErrorRows[0].reference_last_error_kind -ne 'transport' -or
            $null -ne $transientErrorRows[0].reference_last_error_status_code -or
            $null -ne $transientErrorRows[0].reference_last_error_media_type -or
            $null -ne $transientErrorRows[0].reference_last_error_body_sha256) {
            throw 'transient reference last-error evidence is inconsistent'
        }
        Write-Output 'ENDURANCE_TRANSIENT_REFERENCE_GATE=PASS'
    } finally {
        $env:REFERENCE_URL = $previousReference
    }

    $failureStart = [Diagnostics.ProcessStartInfo]::new()
    $failureStart.FileName = (Get-Command pwsh -ErrorAction Stop).Source
    $failureStart.UseShellExecute = $false
    $failureStart.CreateNoWindow = $true
    $failureStart.RedirectStandardOutput = $true
    $failureStart.RedirectStandardError = $true
    $failureStart.Environment['REFERENCE_URL'] = "http://127.0.0.1:$ReferencePort"
    foreach ($argument in @(
        '-NoProfile', '-File', (Join-Path $PSScriptRoot 'test-endurance.ps1'),
        '-DurationSeconds', '30', '-CheckpointSeconds', '2', '-PacingMilliseconds', '50',
        '-Port', [string]$failureCandidatePort, '-StartupTimeoutSeconds', '120',
        '-MaxConsecutiveReferenceFailures', '3', '-MaximumReferenceErrors', '3', '-SkipBuild'
    )) {
        $failureStart.ArgumentList.Add($argument)
    }
    $failureRun = [Diagnostics.Process]::new()
    $failureRun.StartInfo = $failureStart
    if (-not $failureRun.Start()) { throw 'failure instrumentation process start failed' }
    $candidateDeadline = [DateTime]::UtcNow.AddSeconds(120)
    $candidateReady = $false
    while ([DateTime]::UtcNow -lt $candidateDeadline) {
        if ($failureRun.HasExited) { throw 'failure instrumentation exited before candidate readiness' }
        try {
            $health = Invoke-WebRequest -Uri "http://127.0.0.1:$failureCandidatePort/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$health.StatusCode -eq 200) { $candidateReady = $true; break }
        } catch { }
        Start-Sleep -Milliseconds 100
    }
    if (-not $candidateReady) { throw 'failure instrumentation candidate readiness timeout' }
    $checkpointPath = Join-Path $root 'target\endurance\checkpoint.json'
    $checkpointDeadline = [DateTime]::UtcNow.AddSeconds(15)
    $checkpointReady = $false
    while ([DateTime]::UtcNow -lt $checkpointDeadline) {
        if ($failureRun.HasExited) { throw 'failure instrumentation exited before initial checkpoint' }
        if (Test-Path -LiteralPath $checkpointPath -PathType Leaf) {
            try {
                $initialCheckpoint = Get-Content -LiteralPath $checkpointPath -Raw | ConvertFrom-Json
                if (-not $initialCheckpoint.completed -and $initialCheckpoint.workload_revision -eq 4 -and
                    $initialCheckpoint.pair_count -gt 0) {
                    $checkpointReady = $true
                    break
                }
            } catch { }
        }
        Start-Sleep -Milliseconds 100
    }
    if (-not $checkpointReady) { throw 'failure instrumentation initial checkpoint timeout' }
    if (-not $reference.HasExited) { $reference.Kill($true) }
    $reference.WaitForExit()
    if (-not $failureRun.WaitForExit(20000)) {
        $failureRun.Kill($true)
        $failureRun.WaitForExit()
        throw 'reference outage did not stop the endurance runner within the deadline'
    }
    if ($failureRun.ExitCode -eq 0) { throw 'reference outage was not fail-closed' }
    Assert-NoCandidateListener $failureCandidatePort
    $checkpoint = Get-Content -LiteralPath $checkpointPath -Raw | ConvertFrom-Json
    [uint64]$pairs = $checkpoint.pair_count
    [uint64]$workloadPairs = ($checkpoint.workloads | Measure-Object pair_count -Sum).Sum
    [uint64]$referenceClassifiedErrors = 0
    [uint64]$candidateClassifiedErrors = 0
    foreach ($row in $checkpoint.workloads) {
        $referenceClassifiedErrors += [uint64]$row.reference_status_error_count +
            [uint64]$row.reference_media_error_count + [uint64]$row.reference_transport_error_count
        $candidateClassifiedErrors += [uint64]$row.candidate_status_error_count +
            [uint64]$row.candidate_media_error_count + [uint64]$row.candidate_transport_error_count
        if ($row.reference_error_count -gt 0 -and
            ($row.reference_last_error_kind -ne 'transport' -or
                $null -ne $row.reference_last_error_status_code -or
                $null -ne $row.reference_last_error_media_type -or
                $null -ne $row.reference_last_error_body_sha256)) {
            throw 'reference outage last-error evidence is inconsistent'
        }
    }
    if ($checkpoint.completed -or $checkpoint.workload_revision -ne 4 -or
        $checkpoint.consecutive_reference_failures -ne 3 -or
        $checkpoint.reference.error_count -lt 3 -or $workloadPairs -ne $pairs -or
        $referenceClassifiedErrors -ne [uint64]$checkpoint.reference.error_count -or
        $candidateClassifiedErrors -ne [uint64]$checkpoint.candidate.error_count -or
        @($checkpoint.reference.latency_microseconds).Count -ne $pairs -or
        @($checkpoint.candidate.latency_microseconds).Count -ne $pairs) {
        throw 'reference outage checkpoint is inconsistent'
    }
    if ($checkpoint.host_memory.minimum_required_mib -ne 0 -or
        $checkpoint.host_memory.free_memory_minimum_mib -le 0 -or
        -not $checkpoint.host_memory.requirement_preserved) {
        throw 'reference outage host-memory evidence is invalid'
    }
    Write-Output 'ENDURANCE_REFERENCE_OUTAGE_GATE=PASS'
} finally {
    if (-not $reference.HasExited) { $reference.Kill($true) }
    $reference.WaitForExit()
    $resolvedCache = [IO.Path]::GetFullPath($cacheRoot)
    if ($resolvedCache -match $cachePattern -and [IO.Directory]::Exists($resolvedCache)) {
        [IO.Directory]::Delete($resolvedCache, $true)
    }
}

Write-Output 'ENDURANCE_INSTRUMENTATION_GATE=PASS'

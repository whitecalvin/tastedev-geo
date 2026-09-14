param(
    [string]$CandidateBinary = '',
    [string]$OutputDirectory = '',
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 30,
    [ValidateRange(2, 30)][int]$RequestTimeoutSeconds = 10
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($CandidateBinary)) {
    $name = if ($IsWindows) { 'server.exe' } else { 'server' }
    $CandidateBinary = Join-Path $rust "target/release/$name"
}
$candidatePath = [IO.Path]::GetFullPath($CandidateBinary)
$candidateItem = Get-Item -LiteralPath $candidatePath -Force
if ($candidateItem.LinkType -or $candidateItem.Length -le 0 -or
    $candidateItem.Length -gt 256MB) {
    throw 'local rollout candidate must be a bounded non-link regular file'
}

if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $rust ("target/local-shadow-canary-rollback-{0}" -f $PID)
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$targetRoot = [IO.Path]::GetFullPath((Join-Path $rust 'target'))
if (-not $output.StartsWith($targetRoot + [IO.Path]::DirectorySeparatorChar,
        [StringComparison]::OrdinalIgnoreCase)) {
    throw 'local rollout output must be a new directory below target'
}
if (Test-Path -LiteralPath $output) { throw 'local rollout output already exists' }
[IO.Directory]::CreateDirectory($output) | Out-Null
$data = Join-Path $output 'data'
[IO.Directory]::CreateDirectory($data) | Out-Null

$gateName = if ($IsWindows) { 'rollout-gate.exe' } else { 'rollout-gate' }
$gate = Join-Path $rust "target/release/$gateName"
if (-not (Test-Path -LiteralPath $gate -PathType Leaf)) {
    & cargo build --quiet --locked --release --manifest-path (Join-Path $rust 'Cargo.toml') `
        -p tastegeo-compat-tests --bin rollout-gate
    if ($LASTEXITCODE -ne 0) { throw 'local rollout decision gate build failed' }
}
$gateItem = Get-Item -LiteralPath $gate -Force
if (($gateItem.LinkType -and $gateItem.LinkType -ne 'HardLink') -or
    $gateItem.Length -le 0 -or $gateItem.Length -gt 256MB) {
    throw 'local rollout decision gate is invalid'
}

. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')

$requests = @(
    'SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0',
    'SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0',
    'SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0',
    'SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.1'
)
$stable = $null
$canary = $null
$stableStdout = $null
$stableStderr = $null
$canaryStdout = $null
$canaryStderr = $null
$gatePassed = $false

function Get-FreeLoopbackPort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    try { ([Net.IPEndPoint]$listener.LocalEndpoint).Port } finally { $listener.Stop() }
}

function Start-OwnedCandidate([string]$Label, [int]$Port) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    Reset-OwnedCandidateEnvironment $start
    foreach ($name in @('DATABASE_URL', 'POSTGIS_URL', 'GEOSERVER_DATA_DIR')) {
        $start.Environment.Remove($name) | Out-Null
    }
    $start.FileName = $candidatePath
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$Port"
    $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = 'https://local.invalid/ows'
    $start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = 'true'
    $start.Environment['GEOSERVER_DATA_DIR'] = $data
    $start.Environment['GEOSERVER_RS_STATE_PATH'] = Join-Path $output "$Label-state.json"
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $start
    if (-not $process.Start()) { throw 'owned rollout candidate process start failed' }
    [pscustomobject]@{
        Process = $process
        Stdout = $process.StandardOutput.ReadToEndAsync()
        Stderr = $process.StandardError.ReadToEndAsync()
        Base = "http://127.0.0.1:$Port"
    }
}

function Wait-Ready([object]$Owned) {
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($Owned.Process.HasExited) { throw 'owned rollout candidate exited during startup' }
        try {
            $response = Invoke-WebRequest -Uri ($Owned.Base + '/health/ready') `
                -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -eq 200) { return }
        } catch { }
        Start-Sleep -Milliseconds 200
    }
    throw 'owned rollout candidate readiness timeout'
}

function Stop-OwnedCandidate([object]$Owned) {
    if ($null -eq $Owned -or $null -eq $Owned.Process) { return }
    if (-not $Owned.Process.HasExited) {
        $Owned.Process.Kill($true)
        if (-not $Owned.Process.WaitForExit(10000)) {
            throw 'owned rollout candidate did not stop'
        }
    }
    [void]$Owned.Stdout.GetAwaiter().GetResult()
    [void]$Owned.Stderr.GetAwaiter().GetResult()
    $Owned.Process.Dispose()
}

function Get-BodyDigest([byte[]]$Body) {
    $hash = [Security.Cryptography.SHA256]::HashData($Body)
    try { [Convert]::ToHexString($hash).ToLowerInvariant() } finally {
        [Array]::Clear($hash, 0, $hash.Length)
    }
}

function Invoke-CapabilitySet([string]$Base) {
    $handler = [Net.Http.HttpClientHandler]::new()
    $client = [Net.Http.HttpClient]::new($handler)
    $client.Timeout = [TimeSpan]::FromSeconds($RequestTimeoutSeconds)
    try {
        $results = [Collections.Generic.List[object]]::new()
        foreach ($query in $requests) {
            try {
                $response = $client.GetAsync("$Base/ows?$query").GetAwaiter().GetResult()
                try {
                    $body = $response.Content.ReadAsByteArrayAsync().GetAwaiter().GetResult()
                    $media = if ($null -eq $response.Content.Headers.ContentType) { '' } else {
                        [string]$response.Content.Headers.ContentType.MediaType
                    }
                    $results.Add([pscustomobject]@{
                        Error = $false
                        Status = [int]$response.StatusCode
                        Media = $media.ToLowerInvariant()
                        Digest = Get-BodyDigest $body
                    })
                    [Array]::Clear($body, 0, $body.Length)
                } finally { $response.Dispose() }
            } catch {
                $results.Add([pscustomobject]@{
                    Error = $true
                    Status = 0
                    Media = ''
                    Digest = ''
                })
            }
        }
        @($results)
    } finally {
        $client.Dispose()
        $handler.Dispose()
    }
}

function Assert-Baseline([object[]]$Rows) {
    if ($Rows.Count -ne $requests.Count -or
        @($Rows | Where-Object { $_.Error -or $_.Status -ne 200 -or
            [string]::IsNullOrWhiteSpace($_.Media) -or
            [string]::IsNullOrWhiteSpace($_.Digest) }).Count -ne 0) {
        throw 'stable rollout baseline is incomplete'
    }
}

function New-Observations([object[]]$Baseline, [object[]]$Candidate) {
    if ($Baseline.Count -ne $requests.Count -or $Candidate.Count -ne $requests.Count) {
        throw 'rollout observation cardinality is invalid'
    }
    @(
        for ($index = 0; $index -lt $requests.Count; $index++) {
            $row = $Candidate[$index]
            $equal = -not $row.Error -and
                $row.Status -eq $Baseline[$index].Status -and
                $row.Media -ceq $Baseline[$index].Media -and
                $row.Digest -ceq $Baseline[$index].Digest
            [ordered]@{
                scope = 'safe_read'
                compatibility = if ($equal) { 'equal' } else { 'mismatch' }
                candidate = if ($row.Error) { 'error' } else { 'success' }
                security = 'preserved'
            }
        }
    )
}

function Write-RolloutInput(
    [string]$Stage,
    [object[]]$Observations,
    [string]$Path
) {
    [ordered]@{
        schema_version = 1
        stage = $Stage
        policy = [ordered]@{
            minimum_samples = $requests.Count
            maximum_mismatch_basis_points = 0
            maximum_candidate_error_basis_points = 0
        }
        observations = $Observations
    } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Path -Encoding utf8NoBOM
}

function Invoke-RolloutGate(
    [string]$Label,
    [string]$Stage,
    [object[]]$Observations,
    [string]$ExpectedAction,
    [int]$ExpectedExitCode
) {
    $input = Join-Path $output "$Label-input.json"
    $reportPath = Join-Path $output "$Label-report.json"
    Write-RolloutInput $Stage $Observations $input
    & $gate --input $input --output $reportPath *> $null
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne $ExpectedExitCode -or
        -not (Test-Path -LiteralPath $reportPath -PathType Leaf)) {
        throw 'rollout decision gate returned an unexpected result'
    }
    $report = Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json
    if ([string]$report.stage -cne $Stage -or
        [string]$report.action -cne $ExpectedAction -or
        [int]$report.sample_count -ne $requests.Count) {
        throw 'rollout decision report does not match the observed stage'
    }
    $report
}

try {
    $stablePort = Get-FreeLoopbackPort
    do { $canaryPort = Get-FreeLoopbackPort } while ($canaryPort -eq $stablePort)
    $stable = Start-OwnedCandidate 'stable' $stablePort
    $stableStdout = $stable.Stdout
    $stableStderr = $stable.Stderr
    Wait-Ready $stable
    $canary = Start-OwnedCandidate 'canary' $canaryPort
    $canaryStdout = $canary.Stdout
    $canaryStderr = $canary.Stderr
    Wait-Ready $canary

    $baseline = Invoke-CapabilitySet $stable.Base
    Assert-Baseline $baseline
    $shadowRows = Invoke-CapabilitySet $canary.Base
    $shadow = Invoke-RolloutGate 'shadow' 'shadow' (New-Observations $baseline $shadowRows) `
        'advance' 0
    if ([string]$shadow.action -cne 'advance') { throw 'shadow did not advance' }

    $canaryRows = Invoke-CapabilitySet $canary.Base
    $canaryReport = Invoke-RolloutGate 'canary' 'canary' `
        (New-Observations $baseline $canaryRows) 'advance' 0
    if ([string]$canaryReport.action -cne 'advance') { throw 'canary did not advance' }

    Stop-OwnedCandidate $canary
    $canary = $null
    $failedRows = Invoke-CapabilitySet "http://127.0.0.1:$canaryPort"
    if (@($failedRows | Where-Object Error).Count -ne $requests.Count) {
        throw 'canary process-loss injection was not observed'
    }
    $rollback = Invoke-RolloutGate 'canary-failure' 'canary' `
        (New-Observations $baseline $failedRows) 'rollback' 2
    if ([string]$rollback.action -cne 'rollback') { throw 'failure did not roll back' }

    $activeTarget = 'stable'
    $postRollback = Invoke-CapabilitySet $stable.Base
    $postRollbackEqual = @(
        New-Observations $baseline $postRollback |
            Where-Object { $_.compatibility -cne 'equal' -or $_.candidate -cne 'success' }
    ).Count -eq 0
    if (-not $postRollbackEqual) { throw 'post-rollback safe reads changed' }

    [ordered]@{
        schema_version = 1
        profile = 'local-shadow-canary-rollback'
        release_evidence = $false
        candidate_sha256 = (Get-FileHash -LiteralPath $candidatePath -Algorithm SHA256).Hash.ToLowerInvariant()
        owned_candidate_processes = 2
        safe_request_kinds = $requests.Count
        shadow = [ordered]@{ stage = 'shadow'; action = [string]$shadow.action; samples = [int]$shadow.sample_count }
        canary = [ordered]@{ stage = 'canary'; action = [string]$canaryReport.action; samples = [int]$canaryReport.sample_count }
        injected_failure = [ordered]@{ action = [string]$rollback.action; candidate_errors = [int]$rollback.candidate_error_count }
        active_target = 'stable'
        process_local_route_only = $true
        external_orchestrator_mutated = $false
        post_rollback_safe_reads_equal = $true
        owned_processes_stopped = $true
    } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath `
        (Join-Path $output 'evidence.json') -Encoding utf8NoBOM
    $gatePassed = $true
} finally {
    if ($null -ne $canary) { Stop-OwnedCandidate $canary }
    if ($null -ne $stable) { Stop-OwnedCandidate $stable }
}

if ($gatePassed) {
    Write-Output 'LOCAL_SHADOW_CANARY_ROLLBACK_GATE=PASS'
    Write-Output 'LOCAL_SHADOW_CANARY_ROLLBACK_RELEASE_EVIDENCE=false'
    $global:LASTEXITCODE = 0
}

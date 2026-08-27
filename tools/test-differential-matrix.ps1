param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$matrixPath = Join-Path $root 'docs\differential-compatibility-matrix.json'
$matrix = Get-Content -LiteralPath $matrixPath -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 20
$cases = @($matrix.cases | Sort-Object id)
$cancellationObservationMarkers = [ordered]@{
    REFERENCE_BACKEND_LOCK_WAIT_OBSERVED = 'True|False'
    REFERENCE_BACKEND_DISCONNECT_CANCELLATION = 'True|False'
    REFERENCE_BACKEND_FOLLOWUP_RECOVERED = 'True|False'
    REFERENCE_BACKEND_REQUEST_EARLY_STATUS = 'none|[1-5][0-9]{2}'
    REFERENCE_BACKEND_REQUEST_EARLY_FAILURE = 'none|timeout|cancelled|transport|other'
    REFERENCE_BACKEND_REQUEST_EARLY_CATEGORY = '[A-Za-z0-9_.-]{1,80}'
    CANDIDATE_BACKEND_LOCK_WAIT_OBSERVED = 'True|False'
    CANDIDATE_BACKEND_DISCONNECT_CANCELLATION = 'True|False'
    CANDIDATE_BACKEND_FOLLOWUP_RECOVERED = 'True|False'
    CANDIDATE_BACKEND_REQUEST_EARLY_STATUS = 'none|[1-5][0-9]{2}'
    CANDIDATE_BACKEND_REQUEST_EARLY_FAILURE = 'none|timeout|cancelled|transport|other'
    CANDIDATE_BACKEND_REQUEST_EARLY_CATEGORY = '[A-Za-z0-9_.-]{1,80}'
}

function Get-CancellationObservationMarkers([string]$Text) {
    foreach ($entry in $cancellationObservationMarkers.GetEnumerator()) {
        $name = [string]$entry.Key
        $pattern = [string]$entry.Value
        $matches = [regex]::Matches(
            $Text, "(?m)^$([regex]::Escape($name))=($pattern)\r?$")
        if ($matches.Count -ne 1) {
            throw "DIFFERENTIAL_CANCELLATION_OBSERVATION_INVALID=$name"
        }
        Write-Output "$name=$($matches[0].Groups[1].Value)"
    }
}

function Assert-MatrixContract {
    if ($matrix.schema_version -ne 1 -or [int]$matrix.request_count_total -ne 76 -or
        $cases.Count -ne 17 -or
        @($cases.id | Sort-Object -Unique).Count -ne 17 -or
        ($cases | Measure-Object request_count -Sum).Sum -ne 76) {
        throw 'differential matrix contract is invalid'
    }
    foreach ($case in $cases) {
        if ([string]$case.id -notmatch '^DIFF-[0-9]{3}$' -or
            [int]$case.request_count -le 0 -or
            [string]::IsNullOrWhiteSpace([string]$case.runner) -or
            [string]::IsNullOrWhiteSpace([string]$case.pass_marker) -or
            [string]::IsNullOrWhiteSpace([string]$case.count_marker)) {
            throw 'differential matrix case contract is invalid'
        }
    }
}

Assert-MatrixContract
if ($SelfTest) {
    $syntheticCancellation = @'
REFERENCE_BACKEND_LOCK_WAIT_OBSERVED=True
REFERENCE_BACKEND_DISCONNECT_CANCELLATION=True
REFERENCE_BACKEND_FOLLOWUP_RECOVERED=True
REFERENCE_BACKEND_REQUEST_EARLY_STATUS=none
REFERENCE_BACKEND_REQUEST_EARLY_FAILURE=cancelled
REFERENCE_BACKEND_REQUEST_EARLY_CATEGORY=client-disconnect
CANDIDATE_BACKEND_LOCK_WAIT_OBSERVED=True
CANDIDATE_BACKEND_DISCONNECT_CANCELLATION=True
CANDIDATE_BACKEND_FOLLOWUP_RECOVERED=True
CANDIDATE_BACKEND_REQUEST_EARLY_STATUS=none
CANDIDATE_BACKEND_REQUEST_EARLY_FAILURE=cancelled
CANDIDATE_BACKEND_REQUEST_EARLY_CATEGORY=client-disconnect
'@
    $forwarded = @(Get-CancellationObservationMarkers $syntheticCancellation)
    if ($forwarded.Count -ne 12 -or
        $forwarded[0] -cne 'REFERENCE_BACKEND_LOCK_WAIT_OBSERVED=True' -or
        $forwarded[-1] -cne 'CANDIDATE_BACKEND_REQUEST_EARLY_CATEGORY=client-disconnect') {
        throw 'differential cancellation observation forwarding self-test failed'
    }
    $missingRejected = $false
    try {
        Get-CancellationObservationMarkers ($syntheticCancellation -replace
            '(?m)^CANDIDATE_BACKEND_REQUEST_EARLY_CATEGORY=.*\r?$', '') | Out-Null
    } catch { $missingRejected = $true }
    if (-not $missingRejected) {
        throw 'differential cancellation observation forwarding accepted a missing marker'
    }
    Write-Output 'DIFFERENTIAL_MATRIX_CASES=17'
    Write-Output 'DIFFERENTIAL_MATRIX_REQUESTS=76'
    Write-Output 'DIFFERENTIAL_MATRIX_SELF_TEST=PASS'
    exit 0
}

if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
    $CandidateBinaryPath = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
}
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
    throw 'CANDIDATE_BINARY_UNAVAILABLE'
}

$passed = 0
$requestTotal = 0
foreach ($case in $cases) {
    $runner = Join-Path $root ([string]$case.runner).Replace(
        '/', [IO.Path]::DirectorySeparatorChar)
    if (-not (Test-Path -LiteralPath $runner -PathType Leaf)) {
        throw "DIFFERENTIAL_RUNNER_SOURCE_MISSING=$($case.id)"
    }
    $arguments = @(
        '-NoProfile', '-File', $runner,
        '-EnvFile', $EnvFile,
        '-CandidateBinaryPath', $CandidateBinaryPath
    )
    if ($RequireReleaseEvidence) { $arguments += '-RequireReleaseEvidence' }
    $output = (& pwsh @arguments 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $output -notmatch ('(?m)^' + [regex]::Escape([string]$case.pass_marker) + '\r?$') -or
        $output -notmatch ('(?m)^' + [regex]::Escape([string]$case.count_marker) + '\r?$')) {
        throw "DIFFERENTIAL_CASE_FAILED=$($case.id)"
    }
    $passed++
    $requestTotal += [int]$case.request_count
    Write-Output "DIFFERENTIAL_CASE $($case.id) PASS REQUESTS=$($case.request_count)"
    if ([string]$case.id -ceq 'DIFF-016') {
        Get-CancellationObservationMarkers $output
    }
}

if ($passed -ne 17 -or $requestTotal -ne 76) {
    throw 'differential matrix execution cardinality is invalid'
}
Write-Output "DIFFERENTIAL_AUTOMATED_PASS=$passed"
Write-Output 'DIFFERENTIAL_PENDING=0'
Write-Output "DIFFERENTIAL_REQUEST_COUNT=$requestTotal"
Write-Output 'DIFFERENTIAL_MATRIX_GATE=PASS'

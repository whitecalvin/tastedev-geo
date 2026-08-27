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
}

if ($passed -ne 17 -or $requestTotal -ne 76) {
    throw 'differential matrix execution cardinality is invalid'
}
Write-Output "DIFFERENTIAL_AUTOMATED_PASS=$passed"
Write-Output 'DIFFERENTIAL_PENDING=0'
Write-Output "DIFFERENTIAL_REQUEST_COUNT=$requestTotal"
Write-Output 'DIFFERENTIAL_MATRIX_GATE=PASS'

param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'coverage-tile-differential-common.ps1')

if ($SelfTest) { Invoke-CoverageTileDifferentialSelfTest 'DIFF-002'; exit 0 }
$resultMarker = 'COVERAGE_TILE_RESULT INDEX='
$countMarker = 'CAPTURE_COUNT=6'
$passMarker = 'WCS_COVERAGE_GATE=PASS'
Invoke-CoverageTileDifferential 'DIFF-002' $EnvFile $CandidateBinaryPath `
    $StartupTimeoutSeconds ([bool]$RequireReleaseEvidence) $resultMarker $countMarker $passMarker

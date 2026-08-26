param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'coverage-tile-differential-common.ps1')

if ($SelfTest) { Invoke-CoverageTileDifferentialSelfTest 'DIFF-017'; exit 0 }
$resultMarker = 'COVERAGE_TILE_RESULT INDEX='
$countMarker = 'CAPTURE_COUNT=2'
$passMarker = 'WMTS_REST_IMAGE_GATE=PASS'
Invoke-CoverageTileDifferential 'DIFF-017' $EnvFile $CandidateBinaryPath `
    $StartupTimeoutSeconds ([bool]$RequireReleaseEvidence) $resultMarker $countMarker $passMarker

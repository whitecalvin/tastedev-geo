param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'coverage-tile-differential-common.ps1')

if ($SelfTest) { Invoke-CoverageTileDifferentialSelfTest 'DIFF-014'; exit 0 }
$resultMarker = 'COVERAGE_TILE_RESULT INDEX='
$countMarker = 'CAPTURE_COUNT=1'
$passMarker = 'WMTS_MATRIX_BOUNDARY_SEMANTIC_DIFFERENTIAL=PASS'
Invoke-CoverageTileDifferential 'DIFF-014' $EnvFile $CandidateBinaryPath `
    $StartupTimeoutSeconds ([bool]$RequireReleaseEvidence) $resultMarker $countMarker $passMarker

param([string]$EnvFile=(Join-Path $PSScriptRoot '..\.env'),[string]$CandidateBinaryPath,
    [ValidateRange(5,120)][int]$StartupTimeoutSeconds=45,
    [switch]$RequireReleaseEvidence,[switch]$SelfTest)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'boundary-authorization-differential-common.ps1')
if ($SelfTest) { Invoke-BoundaryAuthorizationSelfTest 'DIFF-010'; exit 0 }
$resultMarker='BOUNDARY_AUTH_RESULT INDEX='
$countMarker='CAPTURE_COUNT=7'
$passMarker='RESOURCE_BOUNDARY_SEMANTIC_DIFFERENTIAL=PASS'
Invoke-BoundaryAuthorizationDifferential 'DIFF-010' $EnvFile $CandidateBinaryPath `
    $StartupTimeoutSeconds ([bool]$RequireReleaseEvidence) $resultMarker $countMarker $passMarker

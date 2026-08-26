param([string]$EnvFile=(Join-Path $PSScriptRoot '..\.env'),[string]$CandidateBinaryPath,
    [ValidateRange(5,120)][int]$StartupTimeoutSeconds=45,
    [switch]$RequireReleaseEvidence,[switch]$SelfTest)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'boundary-authorization-differential-common.ps1')
if ($SelfTest) { Invoke-BoundaryAuthorizationSelfTest 'DIFF-008'; exit 0 }
$resultMarker='BOUNDARY_AUTH_RESULT INDEX='
$countMarker='CAPTURE_COUNT=5'
$passMarker='AUTHORIZATION_ANONYMOUS_GATE=PASS'
Invoke-BoundaryAuthorizationDifferential 'DIFF-008' $EnvFile $CandidateBinaryPath `
    $StartupTimeoutSeconds ([bool]$RequireReleaseEvidence) $resultMarker $countMarker $passMarker

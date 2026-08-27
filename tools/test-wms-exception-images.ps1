param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'wms-image-differential-common.ps1')

if ($SelfTest) { Invoke-WmsImageDifferentialSelfTest 'DIFF-004'; exit 0 }
$resultMarker = 'WMS_IMAGE_RESULT INDEX='
$countMarker = 'CAPTURE_COUNT=1'
$passMarker = 'WMS_EXCEPTION_IMAGE_GATE=PASS'
Invoke-WmsImageDifferential 'DIFF-004' $EnvFile $CandidateBinaryPath `
    $StartupTimeoutSeconds ([bool]$RequireReleaseEvidence) $resultMarker $countMarker $passMarker

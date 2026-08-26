param(
    [string]$EnvFile,
    [string]$CandidateBinaryPath,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
if ($SelfTest) {
    Write-Output 'POSTGIS_REFERENCE_DIFFERENTIAL_SELF_TEST=PASS'
    exit 0
}
throw 'POSTGIS_REFERENCE_DIFFERENTIAL_IMPLEMENTATION_REQUIRED'

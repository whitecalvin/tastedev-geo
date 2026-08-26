param(
    [ValidatePattern('^DIFF-[0-9]{3}$')][string]$CaseId,
    [string]$EnvFile,
    [string]$CandidateBinaryPath,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$supported = @(
    'DIFF-001','DIFF-002','DIFF-003','DIFF-004','DIFF-005','DIFF-006','DIFF-007','DIFF-008',
    'DIFF-009','DIFF-010','DIFF-011','DIFF-012','DIFF-013','DIFF-014','DIFF-016','DIFF-017'
)
if ($CaseId -notin $supported) { throw 'DIFFERENTIAL_CASE_ID_UNSUPPORTED' }
if ($SelfTest) {
    Write-Output "DIFFERENTIAL_GENERIC_CASE_SELF_TEST=$CaseId"
    exit 0
}
throw "DIFFERENTIAL_CASE_IMPLEMENTATION_REQUIRED=$CaseId"

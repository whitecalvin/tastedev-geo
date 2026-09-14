param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$contractPath = Join-Path $rust 'docs\wfs202-execution-profile.json'
$contract = Get-Content -LiteralPath $contractPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16

if ([int]$contract.schema_version -ne 1 -or
    [string]$contract.versions.default_get_capabilities -cne '2.0.2' -or
    -not [bool]$contract.versions.explicit_200_preserved -or
    [string]$contract.runner.base_contract_version -cne '2.0.0' -or
    [string]$contract.runner.effective_target_protocol_version -cne '2.0.2' -or
    [string]$contract.runner.target_url_binding -cne 'fail-closed' -or
    [int]$contract.runner.exactly_once_attempt -ne 31 -or
    -not [bool]$contract.runner.executed -or
    [string]$contract.official_harness_precondition.status -cne 'patched-local-build-pass' -or
    -not [bool]$contract.official_harness_precondition.resolution.official_suite_observed -or
    [string]$contract.official_harness_precondition.resolution.observation.verdict -cne 'pass' -or
    [int]$contract.official_harness_precondition.resolution.observation.total -ne 183 -or
    [int]$contract.official_harness_precondition.resolution.observation.passed -ne 183 -or
    [int]$contract.official_harness_precondition.resolution.observation.failed -ne 0 -or
    [int]$contract.official_harness_precondition.resolution.observation.skipped -ne 0 -or
    [int]$contract.evidence_policy.required_total -ne 183 -or
    [int]$contract.evidence_policy.required_passed -ne 183 -or
    [int]$contract.evidence_policy.required_failed -ne 0 -or
    [int]$contract.evidence_policy.required_skipped -ne 0) {
    throw 'WFS 2.0.2 execution profile contract is invalid'
}

$wfs = Get-Content -LiteralPath (Join-Path $rust 'crates\tastegeo-wfs\src\lib.rs') `
    -Raw -Encoding UTF8
$server = Get-Content -LiteralPath (Join-Path $rust 'crates\tastegeo-server\src\lib.rs') `
    -Raw -Encoding UTF8
$main = Get-Content -LiteralPath (Join-Path $rust 'crates\tastegeo-server\src\main.rs') `
    -Raw -Encoding UTF8
$runner = Get-Content -LiteralPath (Join-Path $rust 'tools\run-ogc-cite-console.ps1') `
    -Raw -Encoding UTF8

foreach ($required in @(
        'corrigendum_202', 'negotiate_capabilities_version',
        'OperationParsingFailed', 'transaction_response_for_version',
        'wfs_202_profile_is_opt_in_and_preserves_client_selected_200',
        'wfs_202_lock_id_with_query_uses_operation_parsing_failed'
    )) {
    if (-not $wfs.Contains($required, [StringComparison]::Ordinal)) {
        throw "WFS 2.0.2 implementation omits: $required"
    }
}
if (-not $server.Contains('with_wfs_202', [StringComparison]::Ordinal) -or
    -not $server.Contains('OperationParsingFailed', [StringComparison]::Ordinal) -or
    -not $main.Contains('GEOSERVER_RS_WFS_202', [StringComparison]::Ordinal)) {
    throw 'WFS 2.0.2 server binding is incomplete'
}
foreach ($required in @(
        '[switch]$Wfs202ExecutionProfile',
        "GEOSERVER_RS_WFS_202'] = 'true'",
        'Get-EffectiveTargetVersion',
        'wfs_202_execution_profile = [bool]$Wfs202ExecutionProfile',
        'target_protocol_version = $targetProtocolVersion'
    )) {
    if (-not $runner.Contains($required, [StringComparison]::Ordinal)) {
        throw "WFS 2.0.2 runner binding omits: $required"
    }
}

& (Join-Path $rust 'tools\run-ogc-cite-console.ps1') `
    -SuiteId ets-wfs20 -Target candidate -Wfs202ExecutionProfile -SelfTest | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'OGC CITE runner self-test failed' }

Write-Output 'WFS202_CONTRACT=PASS'
Write-Output 'WFS202_RUNNER_BINDING=PASS'
Write-Output 'ATTEMPT31_EXECUTED=TRUE'
Write-Output 'ATTEMPT31_VERDICT=PASS'

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$path = Join-Path $root 'docs\evidence\exact-v0.1.3-ogc-attempt44-failure.json'
$record = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
if ([int]$record.schema_version -ne 1 -or [int]$record.attempt -ne 44 -or
    [string]$record.status -cne 'failed' -or [bool]$record.release_evidence -or
    [int]$record.invocation_count -ne 1 -or
    [string]$record.failed_stage -cne 'authenticated-wfs20-invalid-feature-preflight' -or
    [string]$record.failure_class -cne 'transaction-authorization-exception-contract' -or
    [string]$record.combined_wfs10_table_inventory.status -cne 'PASS' -or
    [int]$record.combined_wfs10_table_inventory.expected -ne 14 -or
    [int]$record.combined_wfs10_table_inventory.actual -ne 14 -or
    [string]$record.fixture_start -cne 'PASS' -or
    [string]$record.database_readiness -cne 'PASS' -or
    [string]$record.authenticated_preflight -cne 'FAIL' -or
    [int]$record.official_suite_invocations -ne 0 -or
    @($record.executed_suites).Count -ne 0 -or
    @($record.unexecuted_suites).Count -ne 7 -or
    [bool]$record.automatic_retry -or -not [bool]$record.resources_preserved -or
    [int]$record.postgis_container_count -ne 1 -or
    [int]$record.postgis_running_container_count -ne 1 -or
    [int]$record.postgis_volume_count -ne 1 -or
    [int]$record.candidate_process_count_after_failure -ne 0 -or
    -not [bool]$record.corrective_action.transaction_authorization_uses_transaction_exception_contract -or
    -not [bool]$record.corrective_action.unknown_transaction_typenames_map_to_invalid_value -or
    [string]$record.corrective_action.stale_getcapabilities_query_xml_post_regression -cne 'PASS' -or
    -not [bool]$record.corrective_action.sanitized_http_observation_added -or
    [bool]$record.corrective_action.response_body_persisted -or
    [int]$record.next_attempt -ne 45 -or [bool]$record.next_attempt_authorized) {
    throw 'exact OGC Attempt 44 failure contract is invalid'
}
foreach ($evidence in @($record.evidence)) {
    $evidencePath = Join-Path $root ([string]$evidence.path)
    $item = Get-Item -LiteralPath $evidencePath -Force
    if ($item.PSIsContainer -or $item.LinkType -or $item.Length -ne [long]$evidence.bytes -or
        (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant() `
            -cne [string]$evidence.sha256) {
        throw "exact OGC Attempt 44 evidence mismatch: $($evidence.path)"
    }
}
Write-Output 'EXACT_V013_OGC_ATTEMPT44_FAILURE=VERIFIED'

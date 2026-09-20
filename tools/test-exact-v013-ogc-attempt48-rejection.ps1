$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$path = Join-Path $root 'docs\evidence\exact-v0.1.3-ogc-attempt48-rejection.json'
$record = Get-Content -LiteralPath $path -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16

if ([int]$record.schema_version -ne 1 -or [int]$record.attempt -ne 48 -or
    [string]$record.qualification_revision -cne
        '327251f1eb55836c492f00be48b71b03c4c3547a' -or
    [string]$record.candidate_source_revision -cne
        '327251f1eb55836c492f00be48b71b03c4c3547a' -or
    [string]$record.candidate_binary_sha256 -cne
        'bda28492a86ebbd4e8b8a1f8823125199aa49b542cf58def3ddc335bb7029ec7' -or
    [int]$record.candidate_build_count -ne 1 -or
    [int]$record.zero_state_runtime_count -ne 1 -or
    [string]$record.authenticated_preflight -cne 'PASS' -or
    [int]$record.official_suite_invocation_count -ne 1 -or
    [int]$record.official_suite_completed_count -ne 1 -or
    [int]$record.candidate_set_accepted_suite_count -ne 0 -or
    @($record.executed_suites).Count -ne 1 -or
    [string]$record.executed_suites[0] -cne 'ets-wms11' -or
    @($record.remaining_suites_not_invoked).Count -ne 6 -or
    [int]$record.wms11.total -ne 92 -or [int]$record.wms11.passed -ne 92 -or
    [int]$record.wms11.failed -ne 0 -or [int]$record.wms11.skipped -ne 0 -or
    -not [bool]$record.wms11.official_suite_passed -or
    [int]$record.wms11.stale_expected_total -ne 88 -or
    [int]$record.wms11.calculated_total -ne
        ([int]$record.wms11.fixed_count + [int]$record.wms11.advertised_layer_count +
            [int]$record.wms11.style_occurrence_count + [int]$record.wms11.srs_count) -or
    [string]$record.failure_class -cne 'stale-cardinality-contract' -or
    [bool]$record.application_compilation_inputs_changed -or
    [bool]$record.application_rebuild_required -or
    -not [bool]$record.existing_candidate_reuse_required -or
    [bool]$record.automatic_retry -or [bool]$record.attempt_reusable -or
    -not [bool]$record.separate_attempt49_authorization_required -or
    [int]$record.preserved_container_count -ne 1 -or
    [int]$record.preserved_volume_count -ne 1 -or
    [int]$record.sanitized_sensitive_pattern_match_count -ne 0 -or
    [bool]$record.release_evidence) {
    throw 'Attempt 48 rejection evidence is invalid'
}

foreach ($digestProperty in @(
        'source_binary_binding_sha256', 'candidate_set_failure_sha256',
        'wms11_execution_manifest_sha256', 'wms11_ctl_summary_sha256',
        'wms11_earl_results_sha256', 'wms11_sanitized_log_sha256'
    )) {
    if ([string]$record.$digestProperty -notmatch '^[0-9a-f]{64}$') {
        throw "Attempt 48 evidence has an invalid digest: $digestProperty"
    }
}

Write-Output 'EXACT_V013_OGC_ATTEMPT48_REJECTION=VERIFIED'

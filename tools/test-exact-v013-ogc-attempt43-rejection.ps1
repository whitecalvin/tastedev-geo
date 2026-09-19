$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$path = Join-Path $root 'docs\evidence\exact-v0.1.3-ogc-attempt43-rejection.json'
$record = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
if ([int]$record.schema_version -ne 1 -or [int]$record.attempt -ne 43 -or
    [string]$record.status -cne 'rejected' -or [bool]$record.release_evidence -or
    [int]$record.invocation_count -ne 1 -or
    [string]$record.failed_stage -cne 'official-wms11-fixed-profile-cardinality' -or
    [string]$record.fixture_start -cne 'PASS' -or
    [string]$record.authenticated_preflight -cne 'PASS' -or
    [int]$record.official_suite_invocations -ne 1 -or
    @($record.executed_suites).Count -ne 1 -or
    [string]$record.executed_suites[0] -cne 'ets-wms11' -or
    @($record.unexecuted_suites).Count -ne 6 -or
    [string]$record.wms11.official_verdict -cne 'pass' -or
    [int]$record.wms11.actual_total -ne 63 -or [int]$record.wms11.actual_passed -ne 63 -or
    [int]$record.wms11.actual_failed -ne 0 -or [int]$record.wms11.actual_skipped -ne 0 -or
    [int]$record.wms11.fixed_expected_total -ne 88 -or
    [int]$record.wms11.cardinality_delta -ne -25 -or
    [int]$record.wms11.advertised_layer_count -ne 7 -or
    [int]$record.wms11.fixed_profile_layer_count -ne 19 -or
    [bool]$record.automatic_retry -or -not [bool]$record.resources_preserved -or
    [int]$record.sensitive_pattern_file_count -ne 0 -or
    [bool]$record.same_candidate_retry_allowed -or
    [string]$record.next_action -cne 'build-and-qualify-a-new-source-bound-candidate') {
    throw 'exact OGC Attempt 43 rejection contract is invalid'
}
foreach ($evidence in @($record.evidence)) {
    $evidencePath = Join-Path $root ([string]$evidence.path)
    $item = Get-Item -LiteralPath $evidencePath -Force
    if ($item.PSIsContainer -or $item.LinkType -or $item.Length -ne [long]$evidence.bytes -or
        (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant() `
            -cne [string]$evidence.sha256) {
        throw "exact OGC Attempt 43 evidence mismatch: $($evidence.path)"
    }
}
Write-Output 'EXACT_V013_OGC_ATTEMPT43_REJECTION=VERIFIED'

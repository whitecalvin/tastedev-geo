$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$path = Join-Path $root 'docs\evidence\exact-v0.1.3-ogc-attempt42-failure.json'
$record = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
if ([int]$record.schema_version -ne 1 -or [int]$record.attempt -ne 42 -or
    [string]$record.status -cne 'failed' -or [bool]$record.release_evidence -or
    [int]$record.invocation_count -ne 1 -or
    [string]$record.failed_stage -cne 'postgis-launcher-environment-admission' -or
    [string]$record.wmts_catalog_admission -cne 'PASS' -or
    [string]$record.wfs_full_applicability_preparation -cne 'PASS' -or
    [string]$record.harness_policy -cne 'PASS' -or
    [string]$record.prebuilt_candidate_admission -cne 'PASS' -or
    [bool]$record.application_rebuilt -or [bool]$record.postgis_container_created -or
    [bool]$record.postgis_volume_created -or [bool]$record.authenticated_preflight_started -or
    [int]$record.official_suite_invocations -ne 0 -or [bool]$record.automatic_retry -or
    -not [bool]$record.resources_preserved -or
    [string]$record.corrective_action.launcher_path_contract -cne 'repository-root' -or
    [string]$record.corrective_action.static_regression -cne 'PASS' -or
    [int]$record.next_attempt -ne 43 -or [bool]$record.next_attempt_authorized) {
    throw 'exact OGC Attempt 42 failure contract is invalid'
}
foreach ($evidence in @($record.evidence)) {
    $evidencePath = Join-Path $root ([string]$evidence.path)
    $item = Get-Item -LiteralPath $evidencePath -Force
    if ($item.PSIsContainer -or $item.LinkType -or $item.Length -ne [long]$evidence.bytes -or
        (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant() `
            -cne [string]$evidence.sha256) {
        throw "exact OGC Attempt 42 evidence mismatch: $($evidence.path)"
    }
}
Write-Output 'EXACT_V013_OGC_ATTEMPT42_FAILURE=VERIFIED'

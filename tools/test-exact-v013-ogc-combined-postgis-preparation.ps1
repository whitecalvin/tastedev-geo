$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$path = Join-Path $root 'docs\evidence\exact-v0.1.3-ogc-combined-postgis-preparation.json'
$record = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
if ([int]$record.schema_version -ne 1 -or
    [string]$record.status -cne 'prepared' -or [bool]$record.release_evidence -or
    [string]$record.root_cause -cne 'combined-postgis-fixture-omitted-wfs10-relations' -or
    [bool]$record.rust_compilation_inputs_changed -or
    [bool]$record.application_rebuild_required -or
    -not [bool]$record.existing_candidate_reuse_required -or
    [int]$record.official_suite_invocations -ne 0 -or [bool]$record.docker_started -or
    [bool]$record.automatic_retry -or
    -not [bool]$record.separate_execution_authorization_required -or
    [int]$record.wfs10_profile.table_count -ne 14 -or
    [string]$record.wfs10_profile.target_database -cne 'cite_wfs20') {
    throw 'combined OGC PostGIS preparation contract is invalid'
}
foreach ($entry in @($record.implementation)) {
    $implementationPath = Join-Path $root ([string]$entry.path)
    $item = Get-Item -LiteralPath $implementationPath -Force
    if ($item.PSIsContainer -or $item.LinkType -or $item.Length -ne [long]$entry.bytes -or
        (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant() `
            -cne [string]$entry.sha256) {
        throw "combined OGC PostGIS implementation mismatch: $($entry.path)"
    }
}
Write-Output 'EXACT_V013_OGC_COMBINED_POSTGIS_PREPARATION=VERIFIED'

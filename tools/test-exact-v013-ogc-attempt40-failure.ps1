$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$path = Join-Path $root 'docs\evidence\exact-v0.1.3-ogc-attempt40-failure.json'
$record = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
if ([int]$record.schema_version -ne 1 -or [int]$record.attempt -ne 40 -or
    [string]$record.status -cne 'failed' -or [bool]$record.release_evidence -or
    [int]$record.invocation_count -ne 1 -or
    [string]$record.failed_stage -cne 'wmts-data-preparation' -or
    [int]$record.source_file_count -ne 227 -or
    [int]$record.materialized_file_count -ne 228 -or
    [string]$record.expected_added_file -cne 'tastegeo-wmts-dimensions.json' -or
    [bool]$record.postgis_container_created -or [bool]$record.postgis_volume_created -or
    [bool]$record.authenticated_preflight_started -or
    [int]$record.official_suite_invocations -ne 0 -or
    [bool]$record.automatic_retry -or -not [bool]$record.resources_preserved -or
    [int]$record.next_attempt -ne 41 -or [bool]$record.next_attempt_authorized) {
    throw 'exact OGC Attempt 40 failure contract is invalid'
}
foreach ($evidence in @($record.evidence)) {
    $evidencePath = Join-Path $root ([string]$evidence.path)
    $item = Get-Item -LiteralPath $evidencePath -Force
    if ($item.PSIsContainer -or $item.LinkType -or $item.Length -ne [long]$evidence.bytes -or
        (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant() `
            -cne [string]$evidence.sha256) {
        throw "exact OGC Attempt 40 evidence mismatch: $($evidence.path)"
    }
}
Write-Output 'EXACT_V013_OGC_ATTEMPT40_FAILURE=VERIFIED'

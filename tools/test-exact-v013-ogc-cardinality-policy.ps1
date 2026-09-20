$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$policyPath = Join-Path $root 'docs\ogc-cite-exact-v013-cardinality-policy.json'
$runnerPath = Join-Path $PSScriptRoot 'run-ogc-cite-candidate-set.ps1'
$policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16
$runner = Get-Content -LiteralPath $runnerPath -Raw -Encoding UTF8

$inventory = $policy.catalog_inventory
$wms11 = $policy.wms11
$wms13 = $policy.wms13
$calculatedWms11 = [int]$wms11.fixed_count +
    ([int]$inventory.style_occurrence_count * [int]$wms11.per_style_occurrence) +
    ([int]$inventory.advertised_layer_count * [int]$wms11.per_layer) +
    ([int]$inventory.srs_count * [int]$wms11.per_srs)
$calculatedWms13 = [int]$wms13.fixed_count +
    ([int]$inventory.style_occurrence_count * [int]$wms13.per_style_occurrence) +
    ([int]$inventory.unique_style_count * [int]$wms13.per_unique_style) +
    ([int]$inventory.advertised_layer_count * [int]$wms13.per_layer) +
    ([int]$inventory.srs_count * [int]$wms13.per_srs)

if ([int]$policy.schema_version -ne 1 -or
    [string]$policy.profile -cne 'exact-v0.1.3-ogc-full-applicability' -or
    [int]$inventory.advertised_layer_count -ne 21 -or
    [int]$inventory.style_occurrence_count -ne 22 -or
    [int]$inventory.unique_style_count -ne 6 -or
    [int]$inventory.srs_count -ne 8 -or
    @($inventory.advertised_layers).Count -ne 21 -or
    @($inventory.style_occurrences).Count -ne 22 -or
    @($inventory.unique_styles).Count -ne 6 -or
    @($inventory.advertised_layers | Sort-Object -Unique).Count -ne 21 -or
    @($inventory.style_occurrences | Sort-Object -Unique).Count -ne 22 -or
    @($inventory.unique_styles | Sort-Object -Unique).Count -ne 6 -or
    $calculatedWms11 -ne 92 -or $calculatedWms13 -ne 231 -or
    [int]$wms11.expected_total -ne $calculatedWms11 -or
    [int]$wms11.expected_passed -ne $calculatedWms11 -or
    [int]$wms11.expected_skipped -ne 0 -or
    [int]$wms13.expected_total -ne $calculatedWms13 -or
    [int]$wms13.expected_passed -ne $calculatedWms13 -or
    [int]$wms13.expected_skipped -ne 0) {
    throw 'exact-v0.1.3 OGC full-applicability cardinality policy is invalid'
}

foreach ($fragment in @(
        "'docs\ogc-cite-exact-v013-cardinality-policy.json'",
        'total = [int]$cardinalityPolicy.wms11.expected_total',
        'total = [int]$cardinalityPolicy.wms13.expected_total',
        'cardinality_policy_sha256 = $cardinalityPolicyRecord.Snapshot.Digest'
    )) {
    if (-not $runner.Contains($fragment, [StringComparison]::Ordinal)) {
        throw 'candidate-set runner differs from the fixed full-applicability cardinality policy'
    }
}

Write-Output 'EXACT_V013_OGC_CARDINALITY_POLICY=PASS'

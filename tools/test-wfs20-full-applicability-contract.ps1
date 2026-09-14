param()

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$contract = Get-Content -LiteralPath (
    Join-Path $rust 'docs\wfs20-full-applicability-contract.json'
) -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16

if ([int]$contract.schema_version -ne 1 -or
    [string]$contract.protocol_version -cne '2.0.0' -or
    [int]$contract.baseline.total -ne 183 -or
    [int]$contract.baseline.passed -ne 158 -or
    [int]$contract.baseline.failed -ne 0 -or
    [int]$contract.baseline.skipped -ne 25) {
    throw 'WFS 2.0 full-applicability baseline contract is invalid'
}
if ([string]$contract.temporal_fixture.calendar_date_storage -cne 'postgres-date' -or
    [string]$contract.temporal_fixture.calendar_date_timezone -cne 'UTC' -or
    [string]$contract.temporal_fixture.calendar_date_xml_suffix -cne 'Z' -or
    [string]$contract.temporal_fixture.date_time_storage -cne 'postgres-timestamptz') {
    throw 'WFS 2.0 temporal fixture timezone contract is invalid'
}
$closable = @($contract.fixture_closable.groups | Measure-Object count -Sum).Sum
if ([int]$contract.fixture_closable.count -ne 24 -or $closable -ne 24 -or
    [int]$contract.version_gated.count -ne 1 -or
    [string]$contract.version_gated.required_protocol_version -cne '2.0.2' -or
    [int]$contract.next_observation.maximum_passed_under_fixed_profile -ne 182 -or
    [int]$contract.next_observation.expected_skipped -ne 1 -or
    [bool]$contract.next_observation.policy_update_allowed_before_observation) {
    throw 'WFS 2.0 applicability closure accounting is invalid'
}

$prepare = Get-Content -LiteralPath (
    Join-Path $PSScriptRoot 'prepare-wfs20-full-applicability-data-dir.ps1'
) -Raw -Encoding UTF8
$sql = Get-Content -LiteralPath (
    Join-Path $PSScriptRoot 'wfs20-cite-isolated\03-full-applicability.sql'
) -Raw -Encoding UTF8
$compose = Get-Content -LiteralPath (
    Join-Path $PSScriptRoot 'wfs20-cite-isolated\compose.attempt.override.yml'
) -Raw -Encoding UTF8
$wfs = Get-Content -LiteralPath (Join-Path $rust 'crates\tastegeo-wfs\src\lib.rs') -Raw -Encoding UTF8
$postgis = Get-Content -LiteralPath (
    Join-Path $rust 'crates\tastegeo-store-postgis\src\lib.rs'
) -Raw -Encoding UTF8

foreach ($required in @(
        'dateTimeProperty', 'dateProperty', 'nillable = ''true''',
        'tastegeo-wfs20-full-applicability.json', '[IO.FileMode]::CreateNew'
    )) {
    if (-not $prepare.Contains($required, [StringComparison]::Ordinal)) {
        throw "WFS 2.0 data_dir preparer omits: $required"
    }
}
foreach ($required in @(
        'AggregateGeoFeature', 'EntitéGénérique',
        "identifier = NULL WHERE id = 'f016'",
        "identifier = NULL WHERE id = 'f017'",
        '"dateProperty" = NULL WHERE id = ''f016''',
        '"dateProperty" = NULL WHERE id = ''f017'''
    )) {
    if (-not $sql.Contains($required, [StringComparison]::Ordinal)) {
        throw "WFS 2.0 applicability SQL omits: $required"
    }
}
if (-not $compose.Contains('TASTEGEO_WFS20_APPLICABILITY_SCRIPT',
        [StringComparison]::Ordinal)) {
    throw 'WFS 2.0 attempt Compose definition omits the applicability SQL mount'
}
foreach ($required in @(
        '<wfs:OtherCRS>', 'gml:LineString', 'gml:Curve', 'gml:Polygon',
        'xsi:nil=\"true\"', 'SchemaTypeHint::Curve', 'SchemaTypeHint::Surface',
        'fn write_xml_date', "output.push('Z')"
    )) {
    if (-not $wfs.Contains($required, [StringComparison]::Ordinal)) {
        throw "WFS 2.0 implementation omits: $required"
    }
}
foreach ($required in @(
        'discover_schema_type_hints', 'SchemaTypeHint::Curve', 'SchemaTypeHint::Surface'
    )) {
    if (-not $postgis.Contains($required, [StringComparison]::Ordinal)) {
        throw "PostGIS schema hint implementation omits: $required"
    }
}

& (Join-Path $PSScriptRoot 'prepare-wfs20-full-applicability-data-dir.ps1') -SelfTest |
    Out-Null
if ($LASTEXITCODE -ne 0) { throw 'WFS 2.0 data_dir preparer self-test failed' }

Write-Output 'WFS20_FULL_APPLICABILITY_ACCOUNTING=PASS'
Write-Output 'WFS20_FULL_APPLICABILITY_FIXTURE_CONTRACT=PASS'

param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [ValidateRange(1024, 65535)][int]$Port = 18092
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$manifest = Join-Path $root 'tests\fixtures\requests\wfs-property-value.json'
$reference = Join-Path $root 'tests\fixtures\reference-wfs-property-value'
$candidate = Join-Path $root ("target\live-differential\wfs-property-value-candidate-{0}" -f $PID)
$report = Join-Path $root ("target\live-differential\wfs-property-value-report-{0}.json" -f $PID)

& (Join-Path $PSScriptRoot 'test-reference-fixtures.ps1') `
    -RequestManifest $manifest -FixtureRoot $reference -EnvFile $EnvFile
if ($LASTEXITCODE -ne 0) { throw 'WFS property-value reference fixture validation failed' }

& (Join-Path $PSScriptRoot 'capture-candidate.ps1') `
    -RequestManifest $manifest -OutputRoot $candidate -EnvFile $EnvFile -Port $Port
if ($LASTEXITCODE -ne 0) { throw 'WFS property-value candidate capture failed' }

& (Join-Path $PSScriptRoot 'compare-live-captures.ps1') `
    -RequestManifest $manifest -ReferenceRoot $reference -CandidateRoot $candidate -ReportPath $report -RequireExact
if ($LASTEXITCODE -ne 0) { throw 'WFS property-value semantic differential failed' }

$result = Get-Content -LiteralPath $report -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
$expectedIds = @(
    'wfs-property-value-label',
    'wfs-property-value-geometry',
    'wfs-property-value-gml-id',
    'wfs-property-value-alternate-namespace',
    'wfs-property-value-stored-query',
    'wfs-property-value-qualified-property',
    'wfs-property-value-text-xml',
    'wfs-property-value-resolve-local',
    'wfs-property-value-resolve-all',
    'wfs-property-value-resolve-depth',
    'wfs-property-value-resolve-invalid',
    'wfs-property-value-resolve-depth-invalid',
    'wfs-property-value-resolve-timeout-invalid',
    'wfs-property-value-nested-label-child',
    'wfs-property-value-nested-label-text',
    'wfs-property-value-nested-geometry-child',
    'wfs-property-value-unknown-direct'
)
$rows = @($result.rows | Where-Object request_id -in $expectedIds)
if ($rows.Count -ne $expectedIds.Count) { throw 'WFS property-value report is incomplete' }
foreach ($row in $rows) {
    if (-not $row.status_equal -or -not $row.content_type_equal -or -not $row.body_equal) {
        throw "WFS property-value differential failed: $($row.request_id)"
    }
}
Write-Output 'WFS_PROPERTY_VALUE_SCALAR_DIFFERENTIAL=PASS'
Write-Output 'WFS_PROPERTY_VALUE_GEOMETRY_DIFFERENTIAL=PASS'
Write-Output 'WFS_PROPERTY_VALUE_GML_ID_DIFFERENTIAL=PASS'
Write-Output 'WFS_PROPERTY_VALUE_ALTERNATE_NAMESPACE_DIFFERENTIAL=PASS'
Write-Output 'WFS_PROPERTY_VALUE_STORED_QUERY_REJECTION_DIFFERENTIAL=PASS'
Write-Output 'WFS_PROPERTY_VALUE_QUALIFIED_PROPERTY_DIFFERENTIAL=PASS'
Write-Output 'WFS_PROPERTY_VALUE_TEXT_XML_DIFFERENTIAL=PASS'
Write-Output 'WFS_PROPERTY_VALUE_PASSIVE_RESOLVE_DIFFERENTIAL=PASS'
Write-Output 'WFS_PROPERTY_VALUE_UNKNOWN_ATTRIBUTE_DIFFERENTIAL=PASS'

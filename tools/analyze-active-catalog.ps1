param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$ReportPath = (Join-Path $PSScriptRoot '..\target\live-differential\catalog-diagnostics.json')
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$allowedVariables = @('GEOSERVER_DATA_DIR', 'POSTGIS_URL')
foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
    if ($line -match '^\s*(?:export\s+)?([A-Z][A-Z0-9_]*)\s*=\s*(.*)$') {
        $name = $Matches[1]
        if ($name -notin $allowedVariables) { continue }
        if (-not [string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($name, 'Process'))) { continue }
        $value = $Matches[2].Trim()
        if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
            $value = $value.Substring(1, $value.Length - 2)
        }
        [Environment]::SetEnvironmentVariable($name, $value, 'Process')
    }
}
if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable('GEOSERVER_DATA_DIR', 'Process'))) {
    throw 'GEOSERVER_DATA_DIR is missing'
}

$json = & cargo run --manifest-path (Join-Path $root 'Cargo.toml') --quiet --bin catalog-diagnostics
if ($LASTEXITCODE -ne 0) { throw 'catalog diagnostics failed' }
$report = $json | ConvertFrom-Json -Depth 16
$directory = Split-Path -Parent $ReportPath
New-Item -ItemType Directory -Path $directory -Force | Out-Null
$report | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $ReportPath -Encoding utf8
Write-Output "CATALOG_SOURCE_WORKSPACES=$($report.source.workspaces)"
Write-Output "CATALOG_SOURCE_STORES=$($report.source.stores)"
Write-Output "CATALOG_SOURCE_RESOURCES=$($report.source.resources)"
Write-Output "CATALOG_SOURCE_LAYERS=$($report.source.layers)"
Write-Output "CATALOG_SOURCE_LAYER_GROUPS=$($report.source.layer_groups)"
Write-Output "CATALOG_ACTIVE_STORES=$($report.active.stores)"
Write-Output "CATALOG_ACTIVE_RESOURCES=$($report.active.resources)"
Write-Output "CATALOG_ACTIVE_LAYERS=$($report.active.layers)"
Write-Output "CATALOG_ACTIVE_LAYER_GROUPS=$($report.active.layer_groups)"
Write-Output "CATALOG_SOURCE_RESOURCE_METADATA=$($report.source_resource_metadata)"
Write-Output "CATALOG_ACTIVE_RESOURCE_METADATA=$($report.active_resource_metadata)"
Write-Output "CATALOG_SOURCE_LAYER_STYLE_SETS=$($report.source_layer_style_sets)"
Write-Output "CATALOG_ACTIVE_LAYER_STYLE_SETS=$($report.active_layer_style_sets)"
Write-Output "CATALOG_SOURCE_ALTERNATE_STYLE_REFERENCES=$($report.source_alternate_style_references)"
Write-Output "CATALOG_ACTIVE_ALTERNATE_STYLE_REFERENCES=$($report.active_alternate_style_references)"
foreach ($entry in $report.source_store_kinds.psobject.Properties | Sort-Object Name) {
    Write-Output "CATALOG_SOURCE_STORE_KIND KIND=$($entry.Name) COUNT=$($entry.Value)"
}
foreach ($entry in $report.active_store_kinds.psobject.Properties | Sort-Object Name) {
    Write-Output "CATALOG_ACTIVE_STORE_KIND KIND=$($entry.Name) COUNT=$($entry.Value)"
}
foreach ($entry in $report.catalog_issue_codes.psobject.Properties | Sort-Object Name) {
    Write-Output "CATALOG_IMPORT_ISSUE CODE=$($entry.Name) COUNT=$($entry.Value)"
}
foreach ($entry in $report.store_issue_codes.psobject.Properties | Sort-Object Name) {
    Write-Output "CATALOG_STORE_ISSUE CODE=$($entry.Name) COUNT=$($entry.Value)"
}
foreach ($entry in $report.store_issue_kind_codes.psobject.Properties | Sort-Object Name) {
    Write-Output "CATALOG_STORE_KIND_ISSUE KEY=$($entry.Name) COUNT=$($entry.Value)"
}
$global:LASTEXITCODE = 0

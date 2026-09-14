$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$descriptions = [ordered]@{
    'ogc-common' = 'OWS request parsing, version negotiation, and protocol-neutral exception models.'
    'catalog' = 'Workspace, store, resource, layer, style, and service catalog domain models.'
    'config' = 'Validated configuration snapshots, persistence, migration, and atomic reload.'
    'geometry' = 'Geometry value types, envelopes, precision policies, and serialization boundaries.'
    'crs' = 'CRS identifiers, axis-order policies, coordinate domains, and transformations.'
    'filter' = 'OGC Filter and CQL syntax, typed expressions, validation, and query planning.'
    'datastore-api' = 'Capability-negotiated streaming vector and raster data-store interfaces.'
    'store-postgis' = '`PostGIS` data-store adapter with bounded streaming and safe query execution.'
    'store-geopackage' = '`GeoPackage` vector data-store adapter.'
    'store-shapefile' = 'Shapefile vector data-store adapter with constrained file access.'
    'store-geotiff' = '`GeoTIFF` and `COG` raster data-store adapter.'
    'style' = '`SLD` and `SE` parsing, validation, and internal style representation.'
    'render' = 'Bounded map rendering, label placement, compositing, and image encoding.'
    'wms' = '`WMS` protocol contracts and execution planning.'
    'wfs' = '`WFS` protocol contracts, streaming feature output, and transactions.'
    'wmts' = '`WMTS` protocol contracts and tile matrix validation.'
    'wcs' = '`WCS` protocol contracts and coverage execution planning.'
    'tile-cache' = 'Canonical tile keys, storage, invalidation, quotas, and stampede protection.'
    'security' = 'Authentication, default-deny authorization, secret handling, and audit decisions.'
    'rest-api' = 'JSON and XML administrative API contracts and atomic catalog mutations.'
    'plugin-api' = 'Versioned extension capabilities, lifecycle, and failure-isolation contracts.'
    'observability' = 'Structured logging, metrics, tracing, health, readiness, and audit events.'
}

foreach ($entry in $descriptions.GetEnumerator()) {
    $crate = Join-Path $root "crates\tastegeo-$($entry.Key)"
    if (-not (Test-Path -LiteralPath $crate)) { & cargo new --lib $crate --vcs none | Out-Null }
    $sourcePath = Join-Path $crate 'src\lib.rs'
    if ((Test-Path -LiteralPath $sourcePath) -and (Get-Content -LiteralPath $sourcePath -Raw -Encoding UTF8) -notmatch 'pub fn add') { continue }
    $symbol = $entry.Key.Replace('-', '_')
    $source = @"
#![doc = "$($entry.Value)"]
#![forbid(unsafe_code)]

/// Stable internal identifier used by workspace wiring and smoke tests.
pub const COMPONENT: &str = "$symbol";

#[cfg(test)]
mod tests {
    use super::COMPONENT;

    #[test]
    fn component_identifier_is_stable() {
        assert_eq!(COMPONENT, "$symbol");
    }
}
"@
    [IO.File]::WriteAllText($sourcePath, $source, (New-Object Text.UTF8Encoding($false)))
}

$serverSource = @'
#![forbid(unsafe_code)]

fn main() {
    println!("GeoServer-Rust server scaffold; runtime not implemented");
}

#[cfg(test)]
mod tests {
    #[test]
    fn binary_scaffold_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "tastegeo-server");
    }
}
'@
$serverPath = Join-Path $root 'crates\tastegeo-server\src\main.rs'
if (-not (Test-Path -LiteralPath $serverPath) -or (Get-Content -LiteralPath $serverPath -Raw -Encoding UTF8) -match 'server scaffold') {
    [IO.File]::WriteAllText($serverPath, $serverSource, (New-Object Text.UTF8Encoding($false)))
}
Write-Output "SCAFFOLDED_CRATES=$($descriptions.Count + 1)"

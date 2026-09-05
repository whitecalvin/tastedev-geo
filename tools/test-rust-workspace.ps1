$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'initialize-rust-toolchain.ps1')
$expected = @(
    'catalog','compat-tests','config','crs','datastore-api','external-services','filter','geometry','lock-postgis','observability',
    'ogc-common','outbound-http','plugin-api','postgis-transport','render','rest-api','security','server','store-geopackage',
    'store-geotiff','store-postgis','store-shapefile','style','tile-cache','wcs','wfs','wms','wmts'
)
$metadata = & $env:CARGO metadata --manifest-path (Join-Path $root 'Cargo.toml') --format-version 1 --no-deps | ConvertFrom-Json -Depth 64
$actual = @($metadata.packages.name | Sort-Object)
foreach ($name in $expected) { if ($name -notin $actual) { throw "Missing workspace crate: $name" } }
foreach ($name in $actual) { if ($name -notin $expected) { throw "Unexpected workspace crate: $name" } }
if ($actual.Count -ne $expected.Count) { throw 'Workspace crate count mismatch' }

foreach ($package in $metadata.packages) {
    $manifest = Get-Content -LiteralPath $package.manifest_path -Raw -Encoding UTF8
    if ($package.name -ne 'compat-tests' -and $manifest -notmatch '(?ms)^\[lints\]\s+workspace\s*=\s*true') {
        throw "$($package.name): workspace lints are not inherited"
    }
}
Write-Output "WORKSPACE_CRATE_COUNT=$($actual.Count)"
Write-Output 'WORKSPACE_VALID=True'

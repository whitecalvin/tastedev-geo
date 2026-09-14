param(
    [string]$FixtureRoot = (Join-Path $PSScriptRoot '..\tests\fixtures\reference-images')
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $root 'tests\fixtures\requests\wms-images.json'
& (Join-Path $PSScriptRoot 'test-reference-fixtures.ps1') -RequestManifest $manifest -FixtureRoot $FixtureRoot

$fixtures = @('wms-getmap-world-png', 'wms-legend-world-jpeg')
foreach ($fixture in $fixtures) {
    $directory = Join-Path $FixtureRoot $fixture
    & cargo run -q -p tastegeo-compat-tests --bin tastegeo-compat-tests --manifest-path (Join-Path $root 'Cargo.toml') -- `
        --kind image `
        --reference (Join-Path $directory 'body.normalized') `
        --candidate (Join-Path $directory 'body.raw') | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "$fixture image golden comparison failed" }
}
Write-Output 'WMS_IMAGE_FIXTURE_GATE=PASS'

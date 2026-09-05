param([switch]$SkipEnvironment)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'initialize-rust-toolchain.ps1')
if (-not $SkipEnvironment) {
    & (Join-Path $PSScriptRoot 'check-environment.ps1')
    if ($LASTEXITCODE -ne 0) { throw 'Phase 0 environment gate failed' }
    & (Join-Path $PSScriptRoot 'test-postgis-rehearsal.ps1') -RequireRelationEvidence
    if ($LASTEXITCODE -ne 0) { throw 'Phase 0 PostGIS rehearsal gate failed' }
}

$inventory = Join-Path $root 'docs\compatibility\feature-inventory.csv'
& (Join-Path $PSScriptRoot 'generate-feature-inventory.ps1') | Out-Null
$firstHash = (Get-FileHash -LiteralPath $inventory -Algorithm SHA256).Hash
& (Join-Path $PSScriptRoot 'generate-feature-inventory.ps1') | Out-Null
$secondHash = (Get-FileHash -LiteralPath $inventory -Algorithm SHA256).Hash
if ($firstHash -ne $secondHash) { throw 'Feature inventory is not deterministic' }
$inventoryRows = @(Import-Csv -LiteralPath $inventory)
$coreRows = @($inventoryRows | Where-Object profile -eq 'core')
if ($coreRows.Count -eq 0) { throw 'Core feature inventory is empty' }
if (@($coreRows | Where-Object status -eq 'unanalyzed').Count -ne 0) {
    throw 'Core feature inventory contains unanalyzed entries'
}
if (@($coreRows | Where-Object compatibility -eq 'unclassified').Count -ne 0) {
    throw 'Core feature inventory contains unclassified entries'
}
if (@($inventoryRows | Where-Object status -notin @('unanalyzed','analyzed','verified')).Count -ne 0) {
    throw 'Feature inventory contains an invalid status'
}
if (@($inventoryRows | Where-Object compatibility -notin @('unclassified','partial','unsupported')).Count -ne 0) {
    throw 'Feature inventory contains an invalid compatibility classification'
}

& (Join-Path $PSScriptRoot 'test-reference-fixtures.ps1')
& (Join-Path $PSScriptRoot 'test-contracts.ps1')
& (Join-Path $PSScriptRoot 'test-env-import-policy.ps1')
& (Join-Path $PSScriptRoot 'test-check-environment-role-policy.ps1')
& (Join-Path $PSScriptRoot 'test-geopackage-deployment-fixture.ps1')
if ($LASTEXITCODE -ne 0) { throw 'GeoPackage deployment fixture gate failed' }

Push-Location $root
try {
    & $env:CARGO fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw 'cargo fmt failed' }
    & $env:CARGO clippy --workspace --all-targets --all-features -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'cargo clippy failed' }
    & $env:CARGO test --workspace
    if ($LASTEXITCODE -ne 0) { throw 'cargo test failed' }
} finally { Pop-Location }

Write-Output 'PHASE0_GATE=PASS'

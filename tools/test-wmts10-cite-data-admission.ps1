$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$initializer = Get-Content -LiteralPath (
    Join-Path $PSScriptRoot 'initialize-wfs20-cite-data-dir.ps1'
) -Raw
$preparer = Get-Content -LiteralPath (
    Join-Path $PSScriptRoot 'prepare-wmts10-cite-attempt-data.ps1'
) -Raw
$sfProfileMaterializer = Get-Content -LiteralPath (
    Join-Path $PSScriptRoot 'materialize-ogc-cite-sf-profile.ps1'
) -Raw
$builder = Get-Content -LiteralPath (
    Join-Path $PSScriptRoot 'build-wmts10-cite-candidate.ps1'
) -Raw
$officialRunner = Get-Content -LiteralPath (
    Join-Path $PSScriptRoot 'run-ogc-cite-console.ps1'
) -Raw
foreach ($required in @(
        'Wmts10Profile',
        'official-combined/data_dir',
        'materialize-wmts10-cite-dimensions.ps1',
        'WMTS10_CITE_DATA_MATERIALIZATION=PASS'
    )) {
    if (-not $initializer.Contains($required, [StringComparison]::Ordinal)) {
        throw "WMTS data initializer omits: $required"
    }
}
foreach ($required in @(
        'SfProfileDirectory',
        'OGC_CITE_SF_PROFILE_MATERIALIZATION=PASS',
        'OGC_CITE_SF_PROFILE_FILE_COUNT=9'
    )) {
    if (-not $preparer.Contains($required, [StringComparison]::Ordinal)) {
        throw "combined OGC data admission omits: $required"
    }
}
foreach ($required in @(
        "profile = 'ogc-cite-sf-postgis-v1'",
        'sf:PrimitiveGeoFeature',
        'OGC CITE sf datastore destination is not zero-state'
    )) {
    if (-not $sfProfileMaterializer.Contains($required, [StringComparison]::Ordinal)) {
        throw "OGC CITE sf profile materializer omits: $required"
    }
}
foreach ($required in @(
        'wmts10-data-admission.pass.marker',
        'optimized-build-invoked.marker',
        'wmts10-authenticated-preflight.pass.marker',
        '$values.GEOSERVER_DATA_DIR = $candidateData.FullName',
        'WMTS official execution admission marker is missing'
    )) {
    if (-not $officialRunner.Contains($required, [StringComparison]::Ordinal)) {
        throw "WMTS official runner admission omits: $required"
    }
}
if ($officialRunner -match
    'if\s*\(\s*-not\s+\$AuthenticatedForwarding\s*\)\s*\{\s*\$values\.GEOSERVER_DATA_DIR') {
    throw 'authenticated WMTS data directory override remains disabled'
}
foreach ($required in @(
        'wmts10-data-admission.pass.marker',
        'source-binding.prebuild.json',
        'optimized-build-invoked.marker',
        'CARGO_BUILD_JOBS',
        "'1'"
    )) {
    if (-not $builder.Contains($required, [StringComparison]::Ordinal)) {
        throw "WMTS optimized build guard omits: $required"
    }
}
foreach ($required in @(
        'wmts-cite-admission',
        'wmts10-data-admission.pass.marker',
        'WMTS10_CITE_CATALOG_IMPORT=PASS',
        'WMTS10_CITE_DIMENSION_COUNT=2'
    )) {
    if (-not $preparer.Contains($required, [StringComparison]::Ordinal)) {
        throw "WMTS data admission preparer omits: $required"
    }
}
& pwsh -NoProfile -File (
    Join-Path $PSScriptRoot 'materialize-wmts10-cite-dimensions.ps1'
) -SelfTest | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'WMTS dimension materializer self-test failed' }

Write-Output 'WMTS10_CITE_DATA_INITIALIZER_INTEGRATION=PASS'
Write-Output 'WMTS10_CITE_CATALOG_ADMISSION_INTEGRATION=PASS'
Write-Output 'WMTS10_CITE_BUILD_GUARD_MARKER=PASS'
Write-Output 'OGC_CITE_SF_PROFILE_ADMISSION_INTEGRATION=PASS'

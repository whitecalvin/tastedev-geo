$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$preflight = Join-Path $PSScriptRoot 'test-ogc-cite-authenticated-candidate-preflight.ps1'
$tokens = $null
$errors = $null
[void][Management.Automation.Language.Parser]::ParseFile(
    $preflight, [ref]$tokens, [ref]$errors
)
if ($errors.Count -ne 0) { throw 'authenticated preflight PowerShell parse failed' }

$source = Get-Content -LiteralPath $preflight -Raw -Encoding UTF8
foreach ($required in @(
        'function Get-PreflightProfileScope',
        'Wfs20 = $true; WfsTransactions = $true; WfsLegacy = $false',
        'Wfs20 = $false; WfsTransactions = $false; WfsLegacy = $false',
        'Wfs20 = $true; WfsTransactions = $true; WfsLegacy = $true',
        'Wms = $false; Wmts = $false; Wcs = $false',
        'Wms = $false; Wmts = $true; Wcs = $false',
        'Wms = $true; Wmts = $true; Wcs = $true',
        'if ($profileScope.Wfs20)',
        'if ($profileScope.WfsTransactions)',
        'if ($profileScope.WfsLegacy)',
        'if ($profileScope.Wms)',
        'if ($profileScope.Wmts)',
        'if ($profileScope.Wcs)'
    )) {
    if (-not $source.Contains($required, [StringComparison]::Ordinal)) {
        throw "authenticated preflight profile scope is incomplete: $required"
    }
}
$wmsAssertions = @([regex]::Matches($source, 'Assert-OgcWmsCapabilityInventory'))
if ($wmsAssertions.Count -ne 1) {
    throw 'authenticated preflight must contain one combined WMS inventory assertion'
}
$pattern = '(?s)if\s*\(\$profileScope\.Wms\)\s*\{\s*' +
    'foreach\s*\(\$wmsVersion\s+in\s+@\(''1\.1\.1'',\s*''1\.3\.0''\)\).*?' +
    'Assert-OgcWmsCapabilityInventory'
if ($source -notmatch $pattern) {
    throw 'combined WMS inventory assertion is not scoped to the final7 profile'
}
if ($source -notmatch 'if \(\$profileScope\.WfsTransactions\)' -or
    $source -notmatch 'preflight CITE stored-query create forwarding failed') {
    throw 'WFS transaction preflight is not retained for the focused WFS profile'
}

Write-Output 'OGC_CITE_PROFILE_SCOPED_PREFLIGHT_TEST=PASS'

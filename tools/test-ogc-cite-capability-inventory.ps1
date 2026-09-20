$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'ogc-cite-capability-inventory.ps1')
$policy = Get-Content -LiteralPath `
    (Join-Path $root 'docs\ogc-cite-exact-v013-cardinality-policy.json') `
    -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16

function New-SyntheticWmsCapability([string]$Version) {
    $axisName = if ($Version -ceq '1.1.1') { 'SRS' } else { 'CRS' }
    $stylesByLayer = @{}
    foreach ($entry in @($policy.catalog_inventory.style_occurrences)) {
        $parts = ([string]$entry).Split('|', 2)
        if (-not $stylesByLayer.ContainsKey($parts[0])) {
            $stylesByLayer[$parts[0]] = [Collections.Generic.List[string]]::new()
        }
        $stylesByLayer[$parts[0]].Add($parts[1])
    }
    $builder = [Text.StringBuilder]::new()
    [void]$builder.Append("<WMS_Capabilities version=`"$Version`"><Capability><Layer>")
    for ($index = 0; $index -lt [int]$policy.catalog_inventory.srs_count; $index++) {
        [void]$builder.Append("<$axisName>TEST:$index</$axisName>")
    }
    foreach ($layer in @($policy.catalog_inventory.advertised_layers)) {
        [void]$builder.Append('<Layer><Name>')
        [void]$builder.Append([Security.SecurityElement]::Escape([string]$layer))
        [void]$builder.Append('</Name>')
        foreach ($style in @($stylesByLayer[[string]$layer])) {
            [void]$builder.Append('<Style><Name>')
            [void]$builder.Append([Security.SecurityElement]::Escape([string]$style))
            [void]$builder.Append('</Name></Style>')
        }
        [void]$builder.Append('</Layer>')
    }
    [void]$builder.Append('</Layer></Capability></WMS_Capabilities>')
    $builder.ToString()
}

foreach ($version in @('1.1.1', '1.3.0')) {
    $content = New-SyntheticWmsCapability $version
    $inventory = Assert-OgcWmsCapabilityInventory -Content $content `
        -Version $version -Policy $policy
    if ($inventory.layers.Count -ne 21 -or $inventory.style_occurrences.Count -ne 22 -or
        $inventory.unique_styles.Count -ne 6 -or $inventory.axis_count -ne 8) {
        throw 'synthetic WMS capability inventory did not reconcile'
    }
    $mutated = $content.Replace('<Layer><Name>cdf:Deletes</Name><Style><Name>dotty</Name></Style></Layer>', '')
    $rejected = $false
    try {
        Assert-OgcWmsCapabilityInventory -Content $mutated -Version $version `
            -Policy $policy | Out-Null
    } catch { $rejected = $true }
    if (-not $rejected) { throw 'WMS capability inventory accepted a missing fixed-profile layer' }
}

Write-Output 'OGC_CITE_CAPABILITY_INVENTORY_SELF_TEST=PASS'

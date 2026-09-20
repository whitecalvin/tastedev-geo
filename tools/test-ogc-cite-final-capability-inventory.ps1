$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'ogc-cite-final-capability-inventory.ps1')

$preflight = Get-Content -LiteralPath `
    (Join-Path $PSScriptRoot 'test-ogc-cite-authenticated-candidate-preflight.ps1') `
    -Raw -Encoding UTF8
foreach ($fragment in @(
        'function Get-OgcResponseText([object]$Content)',
        'if ($Content -is [byte[]])',
        '$legacyContent = Get-OgcResponseText $legacy.Content',
        '$wcsContent = Get-OgcResponseText $wcs.Content'
    )) {
    if (-not $preflight.Contains($fragment, [StringComparison]::Ordinal)) {
        throw 'final capability preflight response normalization contract is incomplete'
    }
}

$wfsTypes = @('cdf:Deletes', 'cgf:Points', 'sf:PrimitiveGeoFeature')
foreach ($version in @('1.0.0', '1.1.0', '2.0.2')) {
    $operations = if ($version -ceq '1.0.0') {
        '<wfs:GetCapabilities/><wfs:DescribeFeatureType/><wfs:GetFeature/>'
    } else {
        '<ows:Operation name="GetCapabilities"/><ows:Operation name="DescribeFeatureType"/><ows:Operation name="GetFeature"/>'
    }
    if ($version -ceq '2.0.2') {
        $operations += '<ows:Operation name="Transaction"/><ows:Operation name="LockFeature"/><ows:Operation name="CreateStoredQuery"/><ows:Operation name="DropStoredQuery"/>'
    }
    $features = ($wfsTypes | ForEach-Object { "<wfs:FeatureType><wfs:Name>$_</wfs:Name></wfs:FeatureType>" }) -join ''
    $operationContainer = if ($version -ceq '1.0.0') {
        "<wfs:Capability><wfs:Request>$operations</wfs:Request></wfs:Capability>"
    } else {
        "<ows:OperationsMetadata>$operations</ows:OperationsMetadata>"
    }
    $xml = "<wfs:WFS_Capabilities xmlns:wfs=`"http://www.opengis.net/wfs/2.0`" xmlns:ows=`"http://www.opengis.net/ows/1.1`" version=`"$version`">$operationContainer<wfs:FeatureTypeList>$features</wfs:FeatureTypeList></wfs:WFS_Capabilities>"
    $result = Assert-OgcWfsCapabilityInventory -Content $xml -Version $version `
        -RequiredFeatureTypes $wfsTypes
    if ($result.required_feature_type_count -ne 3) { throw 'WFS synthetic inventory failed' }
    $rejected = $false
    try {
        Assert-OgcWfsCapabilityInventory -Content $xml.Replace(
            '<wfs:Name>cgf:Points</wfs:Name>', '<wfs:Name>cgf:Missing</wfs:Name>') `
            -Version $version -RequiredFeatureTypes $wfsTypes | Out-Null
    } catch { $rejected = $true }
    if (-not $rejected) { throw 'WFS inventory accepted a missing feature type' }
}

$wmts = @'
<Capabilities xmlns="http://www.opengis.net/wmts/1.0" xmlns:ows="http://www.opengis.net/ows/1.1" version="1.0.0"><ows:OperationsMetadata><ows:Operation name="GetCapabilities"/><ows:Operation name="GetTile"/><ows:Operation name="GetFeatureInfo"/></ows:OperationsMetadata><Contents><Layer><ows:Identifier>sf:PrimitiveGeoFeature</ows:Identifier><Dimension><ows:Identifier>TIME</ows:Identifier></Dimension><Dimension><ows:Identifier>ELEVATION</ows:Identifier></Dimension><TileMatrixSetLink><TileMatrixSet>EPSG:900913</TileMatrixSet><TileMatrixSetLimits/></TileMatrixSetLink></Layer></Contents></Capabilities>
'@
$wmtsResult = Assert-OgcWmtsCapabilityInventory -Content $wmts `
    -DimensionedLayer 'sf:PrimitiveGeoFeature'
if ($wmtsResult.dimensions.Count -ne 2) { throw 'WMTS synthetic inventory failed' }
$rejected = $false
try {
    Assert-OgcWmtsCapabilityInventory -Content $wmts.Replace(
        '<ows:Identifier>ELEVATION</ows:Identifier>', '<ows:Identifier>OTHER</ows:Identifier>') `
        -DimensionedLayer 'sf:PrimitiveGeoFeature' | Out-Null
} catch { $rejected = $true }
if (-not $rejected) { throw 'WMTS inventory accepted a missing dimension' }

$wcs = @'
<wcs:WCS_Capabilities xmlns:wcs="http://www.opengis.net/wcs" version="1.0.0"><wcs:Capability><wcs:Request><wcs:GetCapabilities/><wcs:DescribeCoverage/><wcs:GetCoverage/></wcs:Request></wcs:Capability><wcs:ContentMetadata><wcs:CoverageOfferingBrief><wcs:name>nurc__Arc_Sample</wcs:name></wcs:CoverageOfferingBrief><wcs:CoverageOfferingBrief><wcs:name>sf__sfdem</wcs:name></wcs:CoverageOfferingBrief></wcs:ContentMetadata></wcs:WCS_Capabilities>
'@
$wcsResult = Assert-OgcWcs10CapabilityInventory -Content $wcs `
    -RequiredCoverages @('nurc__Arc_Sample', 'sf__sfdem')
if ($wcsResult.required_coverage_count -ne 2) { throw 'WCS synthetic inventory failed' }
$rejected = $false
try {
    Assert-OgcWcs10CapabilityInventory -Content $wcs `
        -RequiredCoverages @('nurc__Arc_Sample', 'nurc__Missing') | Out-Null
} catch { $rejected = $true }
if (-not $rejected) { throw 'WCS inventory accepted a missing coverage' }

Write-Output 'OGC_CITE_FINAL_CAPABILITY_INVENTORY_SELF_TEST=PASS'

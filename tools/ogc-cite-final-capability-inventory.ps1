$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Read-OgcCapabilityXml([string]$Content, [string]$Label) {
    $document = [Xml.XmlDocument]::new()
    $document.XmlResolver = $null
    try { $document.LoadXml($Content) } catch { throw "$Label capability document is not XML" }
    if ($null -eq $document.DocumentElement) { throw "$Label capability document is empty" }
    $document
}

function Get-OgcLocalNameValues([Xml.XmlDocument]$Document, [string]$ParentName,
        [string]$ChildName) {
    @($Document.SelectNodes(
            "//*[local-name()='$ParentName']/*[local-name()='$ChildName']") |
        ForEach-Object { $_.InnerText.Trim() } |
        Where-Object { -not [string]::IsNullOrWhiteSpace($_) } |
        Sort-Object -Unique)
}

function Assert-OgcWfsCapabilityInventory {
    param(
        [Parameter(Mandatory)] [string]$Content,
        [Parameter(Mandatory)] [ValidateSet('1.0.0', '1.1.0', '2.0.2')] [string]$Version,
        [Parameter(Mandatory)] [string[]]$RequiredFeatureTypes
    )
    $document = Read-OgcCapabilityXml $Content "WFS $Version"
    if ($document.DocumentElement.LocalName -cne 'WFS_Capabilities' -or
        [string]$document.DocumentElement.GetAttribute('version') -cne $Version) {
        throw "WFS $Version capability root differs from the fixed contract"
    }
    $types = Get-OgcLocalNameValues $document 'FeatureType' 'Name'
    $missing = @($RequiredFeatureTypes | Where-Object { $_ -notin $types })
    if ($missing.Count -ne 0) {
        throw "WFS $Version capability feature inventory differs from the fixed contract"
    }
    $operations = @('GetCapabilities', 'DescribeFeatureType', 'GetFeature')
    if ($Version -ceq '2.0.2') {
        $operations += @('Transaction', 'LockFeature', 'CreateStoredQuery', 'DropStoredQuery')
    }
    $advertisedOperations = if ($Version -in @('1.1.0', '2.0.2')) {
        @($document.SelectNodes("//*[local-name()='Operation']/@name") |
            ForEach-Object { $_.Value.Trim() } | Sort-Object -Unique)
    } else {
        @($document.SelectNodes("//*[local-name()='Request']/*") |
            ForEach-Object { $_.LocalName } | Sort-Object -Unique)
    }
    $missingOperations = @($operations | Where-Object { $_ -notin $advertisedOperations })
    if ($missingOperations.Count -ne 0) {
        throw "WFS $Version capability operation inventory differs from the fixed contract: $($missingOperations -join ',')"
    }
    [pscustomobject]@{
        version = $Version
        feature_types = $types
        required_feature_type_count = $RequiredFeatureTypes.Count
        operation_count = $advertisedOperations.Count
    }
}

function Assert-OgcWmtsCapabilityInventory {
    param(
        [Parameter(Mandatory)] [string]$Content,
        [Parameter(Mandatory)] [string]$DimensionedLayer
    )
    $document = Read-OgcCapabilityXml $Content 'WMTS 1.0.0'
    if ($document.DocumentElement.LocalName -cne 'Capabilities' -or
        [string]$document.DocumentElement.GetAttribute('version') -cne '1.0.0') {
        throw 'WMTS capability root differs from the fixed contract'
    }
    $layers = @($document.SelectNodes("//*[local-name()='Layer']"))
    $target = @($layers | Where-Object {
            [string]$_.SelectSingleNode("./*[local-name()='Identifier']").InnerText -ceq
                $DimensionedLayer
        })
    if ($target.Count -ne 1) { throw 'WMTS dimensioned layer inventory differs from the fixed contract' }
    $dimensions = @($target[0].SelectNodes("./*[local-name()='Dimension']/*[local-name()='Identifier']") |
        ForEach-Object { $_.InnerText.Trim().ToUpperInvariant() } | Sort-Object -Unique)
    if (@('TIME', 'ELEVATION') | Where-Object { $_ -notin $dimensions }) {
        throw 'WMTS dimension inventory differs from the fixed contract'
    }
    if (@($target[0].SelectNodes(".//*[local-name()='TileMatrixSetLimits']")).Count -lt 1) {
        throw 'WMTS tile-matrix-set limits inventory differs from the fixed contract'
    }
    foreach ($operation in @('GetCapabilities', 'GetTile', 'GetFeatureInfo')) {
        if (@($document.SelectNodes(
                    "//*[local-name()='Operation' and @name='$operation']")).Count -lt 1) {
            throw 'WMTS operation inventory differs from the fixed contract'
        }
    }
    [pscustomobject]@{
        version = '1.0.0'
        layer_count = $layers.Count
        dimensioned_layer = $DimensionedLayer
        dimensions = $dimensions
        tile_matrix_set_limits = $true
    }
}

function Assert-OgcWcs10CapabilityInventory {
    param(
        [Parameter(Mandatory)] [string]$Content,
        [Parameter(Mandatory)] [string[]]$RequiredCoverages
    )
    $document = Read-OgcCapabilityXml $Content 'WCS 1.0.0'
    if ($document.DocumentElement.LocalName -cne 'WCS_Capabilities' -or
        [string]$document.DocumentElement.GetAttribute('version') -cne '1.0.0') {
        throw 'WCS 1.0 capability root differs from the fixed contract'
    }
    $coverages = Get-OgcLocalNameValues $document 'CoverageOfferingBrief' 'name'
    if (@($RequiredCoverages | Where-Object { $_ -notin $coverages }).Count -ne 0) {
        throw 'WCS 1.0 coverage inventory differs from the fixed contract'
    }
    $advertisedOperations = @($document.SelectNodes("//*[local-name()='Request']/*") |
        ForEach-Object { $_.LocalName } | Sort-Object -Unique)
    if (@('GetCapabilities', 'DescribeCoverage', 'GetCoverage') |
        Where-Object { $_ -notin $advertisedOperations }) {
        throw 'WCS 1.0 operation inventory differs from the fixed contract'
    }
    [pscustomobject]@{
        version = '1.0.0'
        coverages = $coverages
        required_coverage_count = $RequiredCoverages.Count
        operation_count = $advertisedOperations.Count
    }
}

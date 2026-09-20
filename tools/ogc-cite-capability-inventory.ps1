Set-StrictMode -Version Latest

function Get-OgcWmsCapabilityInventory {
    param(
        [Parameter(Mandatory)] [string]$Content,
        [Parameter(Mandatory)] [ValidateSet('1.1.1', '1.3.0')] [string]$Version
    )

    $document = [Xml.XmlDocument]::new()
    $document.PreserveWhitespace = $true
    $document.XmlResolver = $null
    try { $document.LoadXml($Content) } catch { throw 'WMS capability inventory is not XML' }

    $versionAttribute = [string]$document.DocumentElement.GetAttribute('version')
    if ($versionAttribute -cne $Version) { throw 'WMS capability version is invalid' }
    $layers = [Collections.Generic.List[string]]::new()
    $styles = [Collections.Generic.List[string]]::new()
    foreach ($layer in @($document.SelectNodes("//*[local-name()='Layer'][*[local-name()='Name']]"))) {
        $nameNode = $layer.SelectSingleNode("./*[local-name()='Name']")
        $name = [string]$nameNode.InnerText
        if ([string]::IsNullOrWhiteSpace($name)) { throw 'WMS capability layer name is empty' }
        $layers.Add($name)
        foreach ($style in @($layer.SelectNodes("./*[local-name()='Style']/*[local-name()='Name']"))) {
            $styleName = [string]$style.InnerText
            if ([string]::IsNullOrWhiteSpace($styleName)) {
                throw 'WMS capability style name is empty'
            }
            $styles.Add("$name|$styleName")
        }
    }
    $axisElement = if ($Version -ceq '1.1.1') { 'SRS' } else { 'CRS' }
    $axes = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($node in @($document.SelectNodes("//*[local-name()='$axisElement']"))) {
        foreach ($value in ([string]$node.InnerText -split '\s+')) {
            if (-not [string]::IsNullOrWhiteSpace($value)) { [void]$axes.Add($value) }
        }
    }
    [pscustomobject]@{
        layers = @($layers | Sort-Object)
        style_occurrences = @($styles | Sort-Object)
        unique_styles = @($styles | ForEach-Object { ($_ -split '\|', 2)[1] } | Sort-Object -Unique)
        axis_count = $axes.Count
    }
}

function Assert-OgcWmsCapabilityInventory {
    param(
        [Parameter(Mandatory)] [string]$Content,
        [Parameter(Mandatory)] [ValidateSet('1.1.1', '1.3.0')] [string]$Version,
        [Parameter(Mandatory)] $Policy
    )

    $actual = Get-OgcWmsCapabilityInventory -Content $Content -Version $Version
    $expected = $Policy.catalog_inventory
    $expectedLayers = @($expected.advertised_layers | ForEach-Object { [string]$_ } | Sort-Object)
    $expectedStyles = @($expected.style_occurrences | ForEach-Object { [string]$_ } | Sort-Object)
    $expectedUniqueStyles = @($expected.unique_styles | ForEach-Object { [string]$_ } | Sort-Object)
    if ($actual.layers.Count -ne [int]$expected.advertised_layer_count -or
        $actual.style_occurrences.Count -ne [int]$expected.style_occurrence_count -or
        $actual.unique_styles.Count -ne [int]$expected.unique_style_count -or
        $actual.axis_count -ne [int]$expected.srs_count -or
        @(Compare-Object $actual.layers $expectedLayers -SyncWindow 0).Count -ne 0 -or
        @(Compare-Object $actual.style_occurrences $expectedStyles -SyncWindow 0).Count -ne 0 -or
        @(Compare-Object $actual.unique_styles $expectedUniqueStyles -SyncWindow 0).Count -ne 0) {
        throw "WMS $Version capability inventory differs from the fixed full-applicability profile"
    }
    $actual
}

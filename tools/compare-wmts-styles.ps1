param(
    [Parameter(Mandatory = $true)][string]$ReferencePath,
    [Parameter(Mandatory = $true)][string]$CandidatePath
)

$ErrorActionPreference = 'Stop'

function Read-Layers([string]$Path) {
    $settings = [Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $reader = [Xml.XmlReader]::Create((Resolve-Path -LiteralPath $Path), $settings)
    try {
        $document = [Xml.XmlDocument]::new()
        $document.XmlResolver = $null
        $document.Load($reader)
    } finally {
        $reader.Dispose()
    }

    $namespaces = [Xml.XmlNamespaceManager]::new($document.NameTable)
    $namespaces.AddNamespace('wmts', 'http://www.opengis.net/wmts/1.0')
    $namespaces.AddNamespace('ows', 'http://www.opengis.net/ows/1.1')
    $layers = @{}
    foreach ($layer in $document.SelectNodes('//wmts:Contents/wmts:Layer', $namespaces)) {
        $identifier = $layer.SelectSingleNode('ows:Identifier', $namespaces).InnerText
        $styles = @($layer.SelectNodes('wmts:Style', $namespaces) | ForEach-Object {
            [pscustomobject]@{
                identifier = $_.SelectSingleNode('ows:Identifier', $namespaces).InnerText
                default = $_.GetAttribute('isDefault') -eq 'true'
                legends = @($_.SelectNodes('wmts:LegendURL', $namespaces)).Count
            }
        })
        if ($layers.ContainsKey($identifier)) { throw 'duplicate WMTS layer identifier' }
        $layers[$identifier] = $styles
    }
    return $layers
}

$reference = Read-Layers $ReferencePath
$candidate = Read-Layers $CandidatePath
$shared = @($reference.Keys | Where-Object { $candidate.ContainsKey($_) })
$styleCountExact = 0
$legendCountExact = 0
$defaultExact = 0
$styleSetExact = 0
$sequenceExact = 0
foreach ($identifier in $shared) {
    $left = @($reference[$identifier])
    $right = @($candidate[$identifier])
    if ($left.Count -eq $right.Count) { $styleCountExact++ }
    if (($left | Measure-Object legends -Sum).Sum -eq ($right | Measure-Object legends -Sum).Sum) {
        $legendCountExact++
    }
    $leftDefault = @($left | Where-Object default | ForEach-Object identifier)
    $rightDefault = @($right | Where-Object default | ForEach-Object identifier)
    if (($leftDefault -join "`n") -ceq ($rightDefault -join "`n")) { $defaultExact++ }
    $leftIds = @($left | ForEach-Object identifier)
    $rightIds = @($right | ForEach-Object identifier)
    if ((@($leftIds | Sort-Object -CaseSensitive) -join "`n") -ceq
        (@($rightIds | Sort-Object -CaseSensitive) -join "`n")) { $styleSetExact++ }
    if (($leftIds -join "`n") -ceq ($rightIds -join "`n")) { $sequenceExact++ }
}

Write-Output "WMTS_SHARED_LAYERS=$($shared.Count)"
Write-Output "WMTS_STYLE_COUNT_EXACT=$styleCountExact"
Write-Output "WMTS_LEGEND_COUNT_EXACT=$legendCountExact"
Write-Output "WMTS_DEFAULT_STYLE_EXACT=$defaultExact"
Write-Output "WMTS_STYLE_SET_EXACT=$styleSetExact"
Write-Output "WMTS_STYLE_SEQUENCE_EXACT=$sequenceExact"

if ($shared.Count -eq 0 -or
    @($styleCountExact, $legendCountExact, $defaultExact, $styleSetExact, $sequenceExact) |
        Where-Object { $_ -ne $shared.Count }) {
    exit 2
}

Write-Output 'WMTS_STYLE_DIFFERENTIAL_GATE=PASS'

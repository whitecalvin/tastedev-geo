[CmdletBinding()]
param(
    [string]$DataDirectory,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$sqlPath = [IO.Path]::GetFullPath(
    (Join-Path $PSScriptRoot 'wfs20-cite-isolated\03-full-applicability.sql')
)
$composePath = [IO.Path]::GetFullPath(
    (Join-Path $PSScriptRoot 'wfs20-cite-isolated\compose.attempt.override.yml')
)

function Add-FullApplicabilityAttributes([xml]$Document) {
    $attributes = $Document.SelectSingleNode('/featureType/attributes')
    if ($null -eq $attributes) { throw 'feature type attributes are missing' }
    foreach ($name in @('dateTimeProperty', 'dateProperty')) {
        if ($null -ne $attributes.SelectSingleNode("attribute[name='$name']")) {
            throw 'full-applicability attribute already exists'
        }
        $attribute = $Document.CreateElement('attribute')
        foreach ($field in ([ordered]@{
                name = $name; minOccurs = '0'; maxOccurs = '1'; nillable = 'true'
            }).GetEnumerator()) {
            $element = $Document.CreateElement($field.Key)
            $element.InnerText = $field.Value
            [void]$attribute.AppendChild($element)
        }
        [void]$attributes.AppendChild($attribute)
    }
}

function Assert-StaticContract {
    $sql = Get-Content -LiteralPath $sqlPath -Raw -Encoding UTF8
    foreach ($required in @(
            'AggregateGeoFeature', 'EntitéGénérique', 'dateTimeProperty', 'dateProperty',
            "identifier = NULL WHERE id = 'f016'", "identifier = NULL WHERE id = 'f017'",
            '"dateProperty" = NULL WHERE id = ''f016''',
            '"dateProperty" = NULL WHERE id = ''f017'''
        )) {
        if (-not $sql.Contains($required, [StringComparison]::Ordinal)) {
            throw 'full-applicability SQL contract is incomplete'
        }
    }
    $compose = Get-Content -LiteralPath $composePath -Raw -Encoding UTF8
    if (-not $compose.Contains('TASTEGEO_WFS20_APPLICABILITY_SCRIPT',
            [StringComparison]::Ordinal)) {
        throw 'attempt Compose definition does not mount the applicability SQL'
    }
}

Assert-StaticContract
if ($SelfTest) {
    [xml]$sample = '<featureType><attributes/></featureType>'
    Add-FullApplicabilityAttributes $sample
    foreach ($name in @('dateTimeProperty', 'dateProperty')) {
        $node = $sample.SelectSingleNode("/featureType/attributes/attribute[name='$name']")
        if ($null -eq $node -or $node.nillable -cne 'true') {
            throw 'in-memory applicability metadata mutation failed'
        }
    }
    $repeatRejected = $false
    try { Add-FullApplicabilityAttributes $sample } catch { $repeatRejected = $true }
    if (-not $repeatRejected) { throw 'repeated applicability metadata mutation was accepted' }
    [pscustomobject]@{
        schema_version = 1
        sql_contract = 'PASS'
        compose_mount_contract = 'PASS'
        metadata_mutation_contract = 'PASS'
        repeat_apply_rejected = $true
        data_dir_modified = $false
    } | ConvertTo-Json
    exit 0
}
if (-not $Apply) { throw 'Use -SelfTest or explicitly authorize mutation with -Apply' }
if (-not $DataDirectory -or -not [IO.Path]::IsPathFullyQualified($DataDirectory)) {
    throw 'DataDirectory must be an absolute path'
}
$dataRoot = [IO.Path]::GetFullPath($DataDirectory)
$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRoot '.runtime')).TrimEnd(
    [IO.Path]::DirectorySeparatorChar
) + [IO.Path]::DirectorySeparatorChar
if (-not $dataRoot.StartsWith($runtimeRoot, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'DataDirectory must be confined to the repository runtime root'
}
$rootItem = Get-Item -LiteralPath $dataRoot -Force
if (-not $rootItem.PSIsContainer -or $rootItem.LinkType -or
    ($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
    throw 'DataDirectory must be an existing non-linked directory'
}

$targets = @(
    'workspaces\sf\sf\AggregateGeoFeature\featuretype.xml',
    'workspaces\sf\sf\EntitéGénérique\featuretype.xml'
)
foreach ($relative in $targets) {
    $path = [IO.Path]::GetFullPath((Join-Path $dataRoot $relative))
    if (-not $path.StartsWith($dataRoot.TrimEnd([IO.Path]::DirectorySeparatorChar) +
            [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'feature type path escaped DataDirectory'
    }
    $item = Get-Item -LiteralPath $path -Force
    if ($item.LinkType -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'linked feature type metadata is rejected'
    }
    [xml]$document = Get-Content -LiteralPath $path -Raw -Encoding UTF8
    Add-FullApplicabilityAttributes $document
    $settings = [Xml.XmlWriterSettings]::new()
    $settings.Encoding = [Text.UTF8Encoding]::new($false)
    $settings.Indent = $true
    $settings.NewLineChars = "`n"
    $settings.NewLineHandling = [Xml.NewLineHandling]::Replace
    $writer = [Xml.XmlWriter]::Create($path, $settings)
    try { $document.Save($writer) } finally { $writer.Dispose() }
}

$manifestPath = Join-Path $dataRoot 'tastegeo-wfs20-full-applicability.json'
$manifest = [ordered]@{
    schema_version = 1
    profile = 'wfs20-full-applicability-v1'
    metadata_files = $targets
    temporal_properties_per_augmented_type = 2
    nil_fixture_rows = 2
    applicability_sql_sha256 =
        (Get-FileHash -LiteralPath $sqlPath -Algorithm SHA256).Hash.ToLowerInvariant()
}
$json = (($manifest | ConvertTo-Json -Depth 4) -replace "`r", '') + "`n"
$bytes = [Text.UTF8Encoding]::new($false).GetBytes($json)
$stream = [IO.File]::Open(
    $manifestPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None
)
try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
finally { $stream.Dispose(); [Array]::Clear($bytes, 0, $bytes.Length) }

'WFS20_FULL_APPLICABILITY_DATA_DIR=PREPARED'

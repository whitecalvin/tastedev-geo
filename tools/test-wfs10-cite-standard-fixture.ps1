param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [switch]$SourceOnly,
    [switch]$LiveReference,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$requiredTypes = @(
    'cdf:Fifteen', 'cdf:Nulls', 'cdf:Other', 'cdf:Seven',
    'cgf:Lines', 'cgf:MLines', 'cgf:MPoints', 'cgf:MPolygons',
    'cgf:Points', 'cgf:Polygons'
)
$sourceTypes = @(
    'cdf:Deletes', 'cdf:Fifteen', 'cdf:Inserts', 'cdf:Locks', 'cdf:Nulls',
    'cdf:Other', 'cdf:Seven', 'cdf:Updates', 'cgf:Lines', 'cgf:MLines',
    'cgf:MPoints', 'cgf:MPolygons', 'cgf:Points', 'cgf:Polygons'
)
$sqlTables = @(
    'Deletes', 'Fifteen', 'Inserts', 'Lines', 'Locks', 'MLines', 'MPoints',
    'MPolygons', 'Nulls', 'Other', 'Points', 'Polygons', 'Seven', 'Updates'
)

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    if (-not (Test-Path -LiteralPath $EnvFile -PathType Leaf)) { return $null }
    $item = Get-Item -LiteralPath $EnvFile -Force
    if ($item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or $item.Length -gt 1MB) {
        throw 'environment file is invalid'
    }
    $matchedValues = @()
    foreach ($line in Get-Content -LiteralPath $item.FullName -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $matchedValues += $Matches[1].Trim()
        }
    }
    if ($matchedValues.Count -gt 1) { throw "duplicate environment name: $Name" }
    if ($matchedValues.Count -eq 0) { return $null }
    $value = [string]$matchedValues[0]
    if ($value.Length -ge 2 -and
        (($value[0] -eq '"' -and $value[-1] -eq '"') -or
         ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
        $value = $value.Substring(1, $value.Length - 2)
    }
    return $value
}

function Read-SafeXmlBytes([byte[]]$Bytes, [string]$Label) {
    if ($Bytes.Length -le 0 -or $Bytes.Length -gt 8MB -or $Bytes -contains 0) {
        throw "$Label is not bounded XML"
    }
    $text = [Text.Encoding]::UTF8.GetString($Bytes)
    if ($text -match '(?is)<!DOCTYPE|<!ENTITY') { throw "$Label contains a prohibited declaration" }
    $settings = [Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $settings.MaxCharactersInDocument = 8MB
    $reader = [Xml.XmlReader]::Create([IO.StringReader]::new($text), $settings)
    try {
        $document = [Xml.XmlDocument]::new()
        $document.XmlResolver = $null
        $document.Load($reader)
        return $document
    } finally {
        $reader.Dispose()
        $text = $null
        [Array]::Clear($Bytes, 0, $Bytes.Length)
    }
}

function Get-TypeReadiness([string[]]$Names) {
    $unique = @($Names | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } |
        ForEach-Object { $_.Trim() } | Sort-Object -Unique)
    $present = @($requiredTypes | Where-Object { $unique -ccontains $_ })
    [pscustomobject]@{
        Present = $present.Count
        Missing = $requiredTypes.Count - $present.Count
    }
}

function Assert-SourceFixture {
    $source = Get-Setting 'GEOSERVER_SOURCE'
    if ([string]::IsNullOrWhiteSpace($source) -or
        -not [IO.Path]::IsPathFullyQualified($source)) {
        throw 'GEOSERVER_SOURCE is missing or invalid'
    }
    $root = [IO.Path]::GetFullPath((Join-Path $source 'build\cite\wfs10\citewfs-1.0'))
    if (-not (Test-Path -LiteralPath $root -PathType Container)) {
        throw 'WFS 1.0 CITE source fixture is unavailable'
    }
    $rootItem = Get-Item -LiteralPath $root -Force
    if ($rootItem.LinkType -or
        ($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'WFS 1.0 CITE source fixture root is linked'
    }
    $items = @(Get-ChildItem -LiteralPath $root -Recurse -Force)
    if (@($items | Where-Object {
                ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0
            }).Count -ne 0) {
        throw 'WFS 1.0 CITE source fixture contains a linked entry'
    }
    $files = @($items | Where-Object { -not $_.PSIsContainer })
    if ($files.Count -ne 102 -or
        @($files | Where-Object { $_.Length -le 0 -or $_.Length -gt 1MB }).Count -ne 0 -or
        ($files | Measure-Object Length -Sum).Sum -gt 4MB) {
        throw 'WFS 1.0 CITE source fixture file inventory is invalid'
    }
    foreach ($file in @($files | Where-Object { $_.Extension -ceq '.xml' })) {
        $document = Read-SafeXmlBytes ([IO.File]::ReadAllBytes($file.FullName)) 'source fixture XML'
        $document = $null
    }

    $observedTypes = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($file in @($files | Where-Object { $_.Name -ceq 'featuretype.xml' })) {
        $relative = $file.FullName.Substring($root.Length + 1).Replace('\', '/')
        if ($relative -notmatch '^workspaces/(cdf|cgf)/\1/([^/]+)/featuretype\.xml$') {
            throw 'WFS 1.0 CITE feature type path is invalid'
        }
        $prefix = $Matches[1]
        $pathName = $Matches[2]
        $document = Read-SafeXmlBytes ([IO.File]::ReadAllBytes($file.FullName)) 'feature type XML'
        $publicNode = $document.SelectSingleNode(
            '/*[local-name()="featureType"]/*[local-name()="name"]')
        $nativeNode = $document.SelectSingleNode(
            '/*[local-name()="featureType"]/*[local-name()="nativeName"]')
        $publicName = if ($null -eq $publicNode) { '' } else { [string]$publicNode.InnerText }
        $nativeName = if ($null -eq $nativeNode) { '' } else { [string]$nativeNode.InnerText }
        if ($publicName -cne $pathName -or $nativeName -cne $pathName -or
            -not $observedTypes.Add("$prefix`:$publicName")) {
            throw 'WFS 1.0 CITE feature type identity is invalid'
        }
    }
    $expectedSourceTypes = @($sourceTypes | Sort-Object)
    $actualSourceTypes = @($observedTypes | Sort-Object)
    if ($actualSourceTypes.Count -ne $expectedSourceTypes.Count -or
        @(Compare-Object $expectedSourceTypes $actualSourceTypes -SyncWindow 0).Count -ne 0) {
        throw 'WFS 1.0 CITE source feature type set differs'
    }

    foreach ($prefix in @('cdf', 'cgf')) {
        $storePath = Join-Path $root "workspaces\$prefix\$prefix\datastore.xml"
        $document = Read-SafeXmlBytes ([IO.File]::ReadAllBytes($storePath)) 'datastore XML'
        $entries = @($document.SelectNodes('//*[local-name()="entry"]'))
        $keys = @($entries | ForEach-Object { [string]$_.GetAttribute('key') } | Sort-Object -Unique)
        foreach ($requiredKey in @('database', 'dbtype', 'host', 'namespace', 'passwd', 'port', 'user')) {
            if ($keys -cnotcontains $requiredKey) { throw 'WFS 1.0 CITE datastore shape is incomplete' }
        }
        $dbtype = @($entries | Where-Object { $_.GetAttribute('key') -ceq 'dbtype' })
        if ($dbtype.Count -ne 1 -or $dbtype[0].InnerText -notmatch '(?i)postgis') {
            throw 'WFS 1.0 CITE datastore type is invalid'
        }
    }

    $sqlPath = Join-Path $root 'cite_data_postgis2.sql'
    $sqlBytes = [IO.File]::ReadAllBytes($sqlPath)
    try {
        if ($sqlBytes.Length -le 0 -or $sqlBytes.Length -gt 1MB -or $sqlBytes -contains 0) {
            throw 'WFS 1.0 CITE SQL is invalid'
        }
        $sql = [Text.Encoding]::UTF8.GetString($sqlBytes)
        $tables = @([regex]::Matches($sql,
                '(?im)^\s*CREATE\s+TABLE\s+"([A-Za-z][A-Za-z0-9_]*)"') |
            ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
        if ($tables.Count -ne $sqlTables.Count -or
            @(Compare-Object @($sqlTables | Sort-Object) $tables -SyncWindow 0).Count -ne 0) {
            throw 'WFS 1.0 CITE SQL table identity differs'
        }
        $destructive = $sql -match '(?im)^\s*--\s*drop\s+table\s+"' -and
            $sql -match '(?im)^\s*CREATE\s+TABLE\s+"'
        if (-not $destructive) { throw 'WFS 1.0 CITE destructive SQL marker is absent' }
    } finally {
        $sql = $null
        [Array]::Clear($sqlBytes, 0, $sqlBytes.Length)
    }

    $readiness = Get-TypeReadiness $actualSourceTypes
    if ($readiness.Present -ne 10 -or $readiness.Missing -ne 0) {
        throw 'WFS 1.0 CITE required source type set differs'
    }
    Write-Output "WFS10_CITE_SOURCE_FILE_COUNT=$($files.Count)"
    Write-Output "WFS10_CITE_SOURCE_FEATURE_TYPE_COUNT=$($readiness.Present)"
    Write-Output "WFS10_CITE_SOURCE_SQL_TABLE_COUNT=$($tables.Count)"
    Write-Output 'WFS10_CITE_SOURCE_SQL_DESTRUCTIVE=True'
    Write-Output 'WFS10_CITE_SOURCE_FIXTURE_GATE=PASS'
}

function Test-LiveReference {
    $base = Get-Setting 'REFERENCE_URL'
    if ([string]::IsNullOrWhiteSpace($base)) { throw 'REFERENCE_URL is missing' }
    try { $baseUri = [Uri]::new($base) } catch { throw 'REFERENCE_URL is invalid' }
    if ($baseUri.Scheme -notin @('http', 'https') -or -not [string]::IsNullOrEmpty($baseUri.UserInfo) -or
        -not [string]::IsNullOrEmpty($baseUri.Query) -or -not [string]::IsNullOrEmpty($baseUri.Fragment)) {
        throw 'REFERENCE_URL is invalid'
    }
    $uri = [Uri]::new($base.TrimEnd('/') +
        '/wfs?SERVICE=WFS&VERSION=1.0.0&REQUEST=GetCapabilities')
    $headers = @{}
    $authorization = Get-Setting 'REFERENCE_READER_AUTHORIZATION'
    if (-not [string]::IsNullOrWhiteSpace($authorization)) {
        $headers.Authorization = $authorization
    }
    $response = Invoke-WebRequest -Uri $uri -Headers $headers -TimeoutSec 15 `
        -MaximumRedirection 0 -SkipHttpErrorCheck -UseBasicParsing
    if ([int]$response.StatusCode -lt 200 -or [int]$response.StatusCode -gt 299) {
        throw 'WFS 1.0 CITE live reference request failed'
    }
    $bytes = if ($response.Content -is [byte[]]) {
        [byte[]]$response.Content
    } else {
        [Text.Encoding]::UTF8.GetBytes([string]$response.Content)
    }
    $document = Read-SafeXmlBytes $bytes 'live WFS capabilities'
    $names = @($document.SelectNodes(
            '//*[local-name()="FeatureType"]/*[local-name()="Name"]') |
        ForEach-Object { [string]$_.InnerText })
    $readiness = Get-TypeReadiness $names
    Write-Output "WFS10_CITE_LIVE_PRESENT_COUNT=$($readiness.Present)"
    Write-Output "WFS10_CITE_LIVE_MISSING_COUNT=$($readiness.Missing)"
    if ($readiness.Missing -ne 0) {
        Write-Output 'WFS10_CITE_LIVE_FIXTURE_GATE=HOLD'
        exit 3
    }
    Write-Output 'WFS10_CITE_LIVE_FIXTURE_GATE=PASS'
}

function Invoke-SelfTest {
    $ready = Get-TypeReadiness $requiredTypes
    if ($ready.Present -ne 10 -or $ready.Missing -ne 0) {
        throw 'WFS 1.0 CITE exact type self-test failed'
    }
    $missing = Get-TypeReadiness @($requiredTypes | Select-Object -Skip 1)
    if ($missing.Present -ne 9 -or $missing.Missing -ne 1) {
        throw 'WFS 1.0 CITE missing type self-test failed'
    }
    $unsafeRejected = $false
    try {
        $null = Read-SafeXmlBytes ([Text.Encoding]::UTF8.GetBytes(
                '<!DOCTYPE x [<!ENTITY y "z">]><x>&y;</x>')) 'self-test XML'
    } catch { $unsafeRejected = $true }
    if (-not $unsafeRejected) { throw 'WFS 1.0 CITE unsafe XML self-test failed' }
    Write-Output 'WFS10_CITE_STANDARD_FIXTURE_EXACT_TYPES_SELF_TEST=PASS'
    Write-Output 'WFS10_CITE_STANDARD_FIXTURE_XML_SELF_TEST=PASS'
    Write-Output 'WFS10_CITE_STANDARD_FIXTURE_SELF_TEST=PASS'
}

$modes = @($SourceOnly.IsPresent, $LiveReference.IsPresent, $SelfTest.IsPresent)
$modeCount = @($modes | Where-Object { $_ }).Count
if ($modeCount -ne 1) { throw 'exactly one WFS 1.0 CITE fixture mode is required' }
if ($SelfTest) { Invoke-SelfTest; exit 0 }
if ($SourceOnly) { Assert-SourceFixture; exit 0 }
Test-LiveReference

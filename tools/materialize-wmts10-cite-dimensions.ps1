[CmdletBinding()]
param(
    [ValidateRange(1, 99)]
    [int]$AttemptNumber,
    [ValidatePattern('^[A-Za-z_][A-Za-z0-9_.-]*:[A-Za-z_][A-Za-z0-9_.-]*$')]
    [string]$LayerName = 'sf:PrimitiveGeoFeature',
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRoot '.runtime'))
$examplePath = [IO.Path]::GetFullPath(
    (Join-Path $PSScriptRoot 'wmts-cite-isolated/tastegeo-wmts-dimensions.example.json')
)

function Assert-WmtsDimensionContract([object]$Fixture, [string]$ExpectedLayer) {
    if ([int]$Fixture.schema_version -ne 1) {
        throw 'WMTS dimension fixture schema version is invalid'
    }
    $layers = @($Fixture.layers.PSObject.Properties)
    if ($layers.Count -ne 1 -or [string]$layers[0].Name -cne $ExpectedLayer) {
        throw 'WMTS dimension fixture layer binding is invalid'
    }
    $dimensions = @($layers[0].Value)
    if ($dimensions.Count -ne 2 -or
        [string]$dimensions[0].identifier -cne 'TIME' -or
        [string]$dimensions[1].identifier -cne 'ELEVATION' -or
        @($dimensions[0].values).Count -lt 2 -or
        @($dimensions[1].values).Count -lt 2 -or
        [string]::IsNullOrWhiteSpace([string]$dimensions[0].default) -or
        [string]::IsNullOrWhiteSpace([string]$dimensions[1].default)) {
        throw 'WMTS dimension fixture does not provide the required two dimensions'
    }
}

function Write-NewUtf8([string]$Path, [string]$Text) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($Text)
    try {
        $stream = [IO.File]::Open(
            $Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None
        )
        try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
        finally { $stream.Dispose() }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Materialize-WmtsDimensions(
    [string]$AttemptPath,
    [string]$BoundLayer,
    [bool]$WriteEvidence
) {
    $attempt = [IO.Path]::GetFullPath($AttemptPath)
    $prefix = $runtimeRoot.TrimEnd([IO.Path]::DirectorySeparatorChar) +
        [IO.Path]::DirectorySeparatorChar
    if (-not $attempt.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -or
        -not (Test-Path -LiteralPath (
                Join-Path $attempt 'runtime-preparation-state.json'
            ) -PathType Leaf)) {
        throw 'WMTS dimension target is not a prepared attempt'
    }
    $dataDirectory = Join-Path $attempt 'official-combined/data_dir'
    $evidenceDirectory = Join-Path $attempt 'candidate/evidence'
    foreach ($directory in @($dataDirectory, $evidenceDirectory)) {
        $item = Get-Item -LiteralPath $directory -Force
        if (-not $item.PSIsContainer -or $item.LinkType -or
            ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw 'WMTS dimension target directory is linked or invalid'
        }
    }

    $source = Get-Content -LiteralPath $examplePath -Raw -Encoding UTF8 |
        ConvertFrom-Json -Depth 16
    Assert-WmtsDimensionContract $source 'cite:dimensioned'
    $sourceDimensions = @($source.layers.PSObject.Properties)[0].Value
    $materialized = [ordered]@{
        schema_version = 1
        layers = [ordered]@{ $BoundLayer = @($sourceDimensions) }
    }
    $json = ($materialized | ConvertTo-Json -Depth 16) + "`n"
    $parsed = $json | ConvertFrom-Json -Depth 16
    Assert-WmtsDimensionContract $parsed $BoundLayer

    $destination = Join-Path $dataDirectory 'tastegeo-wmts-dimensions.json'
    $temporary = $destination + '.tmp-' + [Guid]::NewGuid().ToString('N')
    try {
        Write-NewUtf8 $temporary $json
        Move-Item -LiteralPath $temporary -Destination $destination -Force
    } finally {
        if (Test-Path -LiteralPath $temporary) {
            Remove-Item -LiteralPath $temporary -Force
        }
    }

    $digest = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($WriteEvidence) {
        $marker = Join-Path $evidenceDirectory 'wmts-dimension-materialization-invoked.marker'
        Write-NewUtf8 $marker ([DateTime]::UtcNow.ToString('O') + "`n")
        $manifest = [ordered]@{
            schema_version = 1
            attempt = $AttemptNumber
            layer = $BoundLayer
            dimension_count = 2
            identifiers = @('TIME', 'ELEVATION')
            fixture_sha256 = "sha256:$digest"
        }
        Write-NewUtf8 (Join-Path $evidenceDirectory 'wmts-dimension-materialization.json') `
            (($manifest | ConvertTo-Json -Depth 6) + "`n")
    }
    $digest
}

if ($SelfTest) {
    [IO.Directory]::CreateDirectory($runtimeRoot) | Out-Null
    $testAttempt = Join-Path $runtimeRoot (
        '.wmts-dimension-selftest-' + [Guid]::NewGuid().ToString('N')
    )
    try {
        foreach ($relative in @(
                'official-combined/data_dir',
                'candidate/evidence'
            )) {
            [IO.Directory]::CreateDirectory((Join-Path $testAttempt $relative)) | Out-Null
        }
        Write-NewUtf8 (Join-Path $testAttempt 'runtime-preparation-state.json') `
            "{`"schema_version`":1}`n"
        Materialize-WmtsDimensions $testAttempt 'sf:PrimitiveGeoFeature' $false | Out-Null
        $result = Get-Content -LiteralPath (
            Join-Path $testAttempt 'official-combined/data_dir/tastegeo-wmts-dimensions.json'
        ) -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 16
        Assert-WmtsDimensionContract $result 'sf:PrimitiveGeoFeature'
        Write-Output 'WMTS10_CITE_DIMENSION_MATERIALIZER=PASS'
        Write-Output 'WMTS10_CITE_DIMENSION_COUNT=2'
    } finally {
        if (Test-Path -LiteralPath $testAttempt) {
            Remove-Item -LiteralPath $testAttempt -Recurse -Force
        }
    }
    exit 0
}

if (-not $Apply) {
    throw 'Use -SelfTest or explicitly authorize materialization with -Apply'
}
$attempt = Join-Path $runtimeRoot "wfs20-cite-attempt-$AttemptNumber"
Materialize-WmtsDimensions $attempt $LayerName $true | Out-Null
Write-Output 'WMTS10_CITE_DIMENSION_MATERIALIZATION=PASS'
Write-Output 'WMTS10_CITE_DIMENSION_COUNT=2'

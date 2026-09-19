[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$DataDirectory,
    [Parameter(Mandatory)] [string]$ProfileDirectory,
    [Parameter(Mandatory)] [string]$EvidencePath,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$required = @(
    'workspaces\sf\namespace.xml',
    'workspaces\sf\workspace.xml',
    'workspaces\sf\sf\datastore.xml',
    'workspaces\sf\sf\AggregateGeoFeature\featuretype.xml',
    'workspaces\sf\sf\AggregateGeoFeature\layer.xml',
    'workspaces\sf\sf\EntitéGénérique\featuretype.xml',
    'workspaces\sf\sf\EntitéGénérique\layer.xml',
    'workspaces\sf\sf\PrimitiveGeoFeature\featuretype.xml',
    'workspaces\sf\sf\PrimitiveGeoFeature\layer.xml'
)

function Get-Directory([string]$Path, [string]$Label) {
    $item = Get-Item -LiteralPath ([IO.Path]::GetFullPath($Path)) -Force
    if (-not $item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "$Label must be a non-linked directory"
    }
    $item
}

function Get-TreeDigest([string]$Root, [string[]]$RelativePaths) {
    $lines = foreach ($relative in $RelativePaths) {
        $path = Join-Path $Root $relative
        $item = Get-Item -LiteralPath $path -Force
        if ($item.PSIsContainer -or $item.LinkType -or
            ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
            $item.Length -le 0 -or $item.Length -gt 8MB) {
            throw 'OGC CITE profile contains an invalid file'
        }
        '{0}  {1}' -f (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant(),
            ($relative -replace '\\', '/')
    }
    $payload = [Text.Encoding]::UTF8.GetBytes(($lines -join "`n") + "`n")
    try { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($payload)).ToLowerInvariant() }
    finally { [Array]::Clear($payload, 0, $payload.Length) }
}

$profile = Get-Directory $ProfileDirectory 'ProfileDirectory'
$actual = @(Get-ChildItem -LiteralPath $profile.FullName -Recurse -File | ForEach-Object {
        $_.FullName.Substring($profile.FullName.Length + 1)
    } | Sort-Object)
$expected = @($required | Sort-Object)
if (($actual -join "`n") -cne ($expected -join "`n")) {
    throw 'OGC CITE sf profile inventory differs from the fixed contract'
}
$profileDigest = Get-TreeDigest $profile.FullName $expected

if ($SelfTest) {
    [pscustomobject]@{
        schema_version = 1
        profile_file_count = $expected.Count
        profile_sha256 = $profileDigest
        data_directory_modified = $false
    } | ConvertTo-Json
    exit 0
}
if (-not $Apply) { throw 'Explicitly authorize OGC CITE sf profile materialization with -Apply' }

$data = Get-Directory $DataDirectory 'DataDirectory'
$evidence = [IO.Path]::GetFullPath($EvidencePath)
if (Test-Path -LiteralPath $evidence) { throw 'OGC CITE profile evidence already exists' }
$destinationStore = Join-Path $data.FullName 'workspaces\sf\sf'
if (Test-Path -LiteralPath $destinationStore) {
    throw 'OGC CITE sf datastore destination is not zero-state'
}

foreach ($relative in $required) {
    $source = Join-Path $profile.FullName $relative
    $destination = Join-Path $data.FullName $relative
    $parent = Split-Path -Parent $destination
    [IO.Directory]::CreateDirectory($parent) | Out-Null
    [IO.File]::WriteAllBytes($destination, [IO.File]::ReadAllBytes($source))
}

$copiedDigest = Get-TreeDigest $data.FullName $expected
if ($copiedDigest -cne $profileDigest) {
    throw 'OGC CITE sf profile copy is not byte-identical'
}
$record = [ordered]@{
    schema_version = 1
    profile = 'ogc-cite-sf-postgis-v1'
    file_count = $expected.Count
    profile_sha256 = $profileDigest
    copied_sha256 = $copiedDigest
    published_layers = @(
        'sf:AggregateGeoFeature', 'sf:EntitéGénérique', 'sf:PrimitiveGeoFeature'
    )
}
$json = (($record | ConvertTo-Json -Depth 6) -replace "`r", '') + "`n"
$bytes = [Text.UTF8Encoding]::new($false).GetBytes($json)
try {
    $stream = [IO.File]::Open($evidence, [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
    finally { $stream.Dispose() }
} finally { [Array]::Clear($bytes, 0, $bytes.Length) }

Write-Output 'OGC_CITE_SF_PROFILE_MATERIALIZATION=PASS'
Write-Output 'OGC_CITE_SF_PROFILE_FILE_COUNT=9'

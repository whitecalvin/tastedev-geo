[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$SourceSql,
    [Parameter(Mandatory)] [string]$DestinationSql,
    [Parameter(Mandatory)] [ValidatePattern('^[0-9a-f]{64}$')]
    [string]$ExpectedSourceSha256,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRoot '.runtime'))
$expectedTables = @(
    'Deletes', 'Fifteen', 'Inserts', 'Lines', 'Locks', 'MLines', 'MPoints',
    'MPolygons', 'Nulls', 'Other', 'Points', 'Polygons', 'Seven', 'Updates'
)

function Get-Sha256([byte[]]$Bytes) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)).ToLowerInvariant()
}

function Write-NewUtf8([string]$Path, [string]$Text) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($Text)
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew,
            [IO.FileAccess]::Write, [IO.FileShare]::None)
        try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
        finally { $stream.Dispose() }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Materialize-Profile(
    [string]$Source,
    [string]$Destination,
    [string]$ExpectedDigest
) {
    if (-not [IO.Path]::IsPathFullyQualified($Source) -or
        -not [IO.Path]::IsPathFullyQualified($Destination)) {
        throw 'WFS 1.0 profile paths must be absolute'
    }
    $sourceItem = Get-Item -LiteralPath ([IO.Path]::GetFullPath($Source)) -Force
    if ($sourceItem.PSIsContainer -or $sourceItem.LinkType -or
        ($sourceItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $sourceItem.Length -le 0 -or $sourceItem.Length -gt 1MB) {
        throw 'WFS 1.0 profile source is invalid'
    }
    $destinationPath = [IO.Path]::GetFullPath($Destination)
    $runtimePrefix = $runtimeRoot.TrimEnd([IO.Path]::DirectorySeparatorChar) +
        [IO.Path]::DirectorySeparatorChar
    if (-not $destinationPath.StartsWith($runtimePrefix,
            [StringComparison]::OrdinalIgnoreCase) -or
        (Test-Path -LiteralPath $destinationPath)) {
        throw 'WFS 1.0 profile destination is not new attempt-local state'
    }
    $parent = Get-Item -LiteralPath (Split-Path -Parent $destinationPath) -Force
    if (-not $parent.PSIsContainer -or $parent.LinkType -or
        ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'WFS 1.0 profile destination parent is invalid'
    }

    $sourceBytes = [IO.File]::ReadAllBytes($sourceItem.FullName)
    try {
        $sourceDigest = Get-Sha256 $sourceBytes
        if ($sourceDigest -cne $ExpectedDigest) {
            throw 'WFS 1.0 profile source digest differs from the pinned input'
        }
        $encoding = [Text.UTF8Encoding]::new($false, $true)
        $sourceText = $encoding.GetString($sourceBytes)
    } finally {
        [Array]::Clear($sourceBytes, 0, $sourceBytes.Length)
    }
    $sourceText = $sourceText.Replace("`r`n", "`n", [StringComparison]::Ordinal)
    if ($sourceText.Contains("`r", [StringComparison]::Ordinal)) {
        throw 'WFS 1.0 profile source contains unsupported line endings'
    }
    $connectPattern = '(?m)^\\connect[ \t]+cite_wfs10[ \t]+cite[ \t]*$'
    if ([regex]::Matches($sourceText, $connectPattern).Count -ne 1 -or
        [regex]::Matches($sourceText, '(?m)^\\connect\b').Count -ne 1) {
        throw 'WFS 1.0 profile database binding is not singular'
    }
    $actualTables = @([regex]::Matches(
            $sourceText, '(?mi)^CREATE[ \t]+TABLE[ \t]+"([^"]+)"[ \t]*\('
        ) | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
    if (($actualTables -join "`n") -cne (($expectedTables | Sort-Object) -join "`n")) {
        throw 'WFS 1.0 profile table inventory differs from the fixed contract'
    }
    $materialized = [regex]::Replace(
        $sourceText, $connectPattern, '\connect cite_wfs20 cite'
    )
    if ([regex]::Matches($materialized, '(?m)^\\connect[ \t]+cite_wfs20[ \t]+cite[ \t]*$').Count -ne 1 -or
        $materialized.Contains('cite_wfs10', [StringComparison]::Ordinal)) {
        throw 'WFS 1.0 profile target database materialization failed'
    }
    Write-NewUtf8 $destinationPath $materialized
    $materializedBytes = [IO.File]::ReadAllBytes($destinationPath)
    try { $materializedDigest = Get-Sha256 $materializedBytes }
    finally { [Array]::Clear($materializedBytes, 0, $materializedBytes.Length) }
    $binding = [ordered]@{
        schema_version = 1
        source_identity = 'geoserver/build/cite/wfs10/citewfs-1.0/cite_data_postgis2.sql'
        source_sha256 = $sourceDigest
        materialized_sha256 = $materializedDigest
        target_database = 'cite_wfs20'
        table_count = $expectedTables.Count
        tables = $expectedTables
    }
    $bindingPath = "$destinationPath.binding.json"
    Write-NewUtf8 $bindingPath ((($binding | ConvertTo-Json -Depth 4) -replace "`r", '') + "`n")
    $binding
}

if ($SelfTest) {
    [IO.Directory]::CreateDirectory($runtimeRoot) | Out-Null
    $temporary = Join-Path $runtimeRoot ('.wfs10-profile-selftest-' + [Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporary) | Out-Null
    $source = Join-Path $temporary 'source.sql'
    $destination = Join-Path $temporary 'materialized.sql'
    $tableSql = $expectedTables | ForEach-Object { "CREATE TABLE `"$_`" (pkey integer);" }
    $text = "\connect cite_wfs10 cite`n" + ($tableSql -join "`n") + "`n"
    Write-NewUtf8 $source $text
    $bytes = [IO.File]::ReadAllBytes($source)
    try { $digest = Get-Sha256 $bytes }
    finally { [Array]::Clear($bytes, 0, $bytes.Length) }
    try {
        $binding = Materialize-Profile $source $destination $digest
        if ([int]$binding.table_count -ne 14 -or
            -not (Test-Path -LiteralPath "$destination.binding.json" -PathType Leaf)) {
            throw 'WFS 1.0 profile self-test binding failed'
        }
        $repeatRejected = $false
        try { Materialize-Profile $source $destination $digest | Out-Null }
        catch { $repeatRejected = $true }
        if (-not $repeatRejected) { throw 'WFS 1.0 profile overwrite was accepted' }
        [pscustomobject]@{
            schema_version = 1
            table_count = $binding.table_count
            database_rebinding = 'PASS'
            digest_binding = 'PASS'
            overwrite_rejected = $true
            docker_started = $false
        } | ConvertTo-Json
    } finally {
        if ([IO.Directory]::Exists($temporary)) { [IO.Directory]::Delete($temporary, $true) }
    }
    exit 0
}
if (-not $Apply) { throw 'Use -SelfTest or explicitly authorize profile materialization with -Apply' }
Materialize-Profile $SourceSql $DestinationSql $ExpectedSourceSha256 | Out-Null
Write-Output 'WFS10_CITE_POSTGIS_PROFILE_MATERIALIZATION=PASS'

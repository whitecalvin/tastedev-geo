[CmdletBinding()]
param(
    [string]$SourceDirectory,
    [string]$DestinationDirectory,
    [ValidateRange(0, 99)] [int]$AttemptNumber = 0,
    [switch]$Wmts10Profile,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRoot '.runtime'))

function Get-BoundedDirectory([string]$Path, [string]$Label) {
    if ([string]::IsNullOrWhiteSpace($Path) -or
        -not [IO.Path]::IsPathFullyQualified($Path)) {
        throw "$Label must be an absolute path"
    }
    $item = Get-Item -LiteralPath ([IO.Path]::GetFullPath($Path)) -Force
    if (-not $item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "$Label must be an existing non-linked directory"
    }
    $item
}

function Get-TreeDigest([string]$Root, [string]$ExcludedRelativePath = '') {
    $files = @(Get-ChildItem -LiteralPath $Root -Recurse -File -Force |
        Where-Object {
            $relative = $_.FullName.Substring($Root.Length + 1).Replace('\', '/')
            [string]::IsNullOrWhiteSpace($ExcludedRelativePath) -or
                $relative -cne $ExcludedRelativePath
        } |
        Sort-Object { $_.FullName.Substring($Root.Length + 1).Replace('\', '/') })
    $lines = foreach ($file in $files) {
        $relative = $file.FullName.Substring($Root.Length + 1).Replace('\', '/')
        $digest = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$relative`t$($file.Length)`t$digest"
    }
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes(($lines -join "`n") + "`n")
    try {
        [pscustomobject]@{
            FileCount = $files.Count
            Digest = [Convert]::ToHexString(
                [Security.Cryptography.SHA256]::HashData($bytes)
            ).ToLowerInvariant()
        }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Copy-PristineTree([string]$Source, [string]$Destination) {
    $sourceItem = Get-BoundedDirectory $Source 'SourceDirectory'
    $destinationItem = Get-BoundedDirectory $Destination 'DestinationDirectory'
    $runtimePrefix = $runtimeRoot.TrimEnd([IO.Path]::DirectorySeparatorChar) +
        [IO.Path]::DirectorySeparatorChar
    if (-not $destinationItem.FullName.StartsWith(
            $runtimePrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'DestinationDirectory must be confined to the repository runtime root'
    }
    if (@(Get-ChildItem -LiteralPath $destinationItem.FullName -Force).Count -ne 0) {
        throw 'DestinationDirectory must be empty'
    }
    $linkedInputs = @(Get-ChildItem -LiteralPath $sourceItem.FullName -Recurse -Force |
        Where-Object {
            $_.LinkType -or
            ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0
        })
    if ($linkedInputs.Count -ne 0) {
        throw 'SourceDirectory contains a linked input'
    }
    $children = @(Get-ChildItem -LiteralPath $sourceItem.FullName -Force)
    if ($children.Count -eq 0) { throw 'SourceDirectory is empty' }

    # Enumerate concrete child paths. Do not combine a wildcard with -LiteralPath.
    foreach ($child in $children) {
        Copy-Item -LiteralPath $child.FullName -Destination $destinationItem.FullName -Recurse
    }

    $sourceBinding = Get-TreeDigest $sourceItem.FullName
    $destinationBinding = Get-TreeDigest $destinationItem.FullName
    if ($sourceBinding.FileCount -eq 0 -or
        $destinationBinding.FileCount -ne $sourceBinding.FileCount -or
        $destinationBinding.Digest -cne $sourceBinding.Digest) {
        throw 'Copied WFS data directory does not match its source'
    }
    $destinationBinding
}

function Invoke-SelfTest {
    [IO.Directory]::CreateDirectory($runtimeRoot) | Out-Null
    $testRoot = [IO.Path]::GetFullPath((Join-Path $runtimeRoot (
                '.wfs20-data-copy-selftest-' + [Guid]::NewGuid().ToString('N')
            )))
    $runtimePrefix = $runtimeRoot.TrimEnd([IO.Path]::DirectorySeparatorChar) +
        [IO.Path]::DirectorySeparatorChar
    if (-not $testRoot.StartsWith($runtimePrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'self-test path escaped the runtime root'
    }
    $source = Join-Path $testRoot 'source'
    $destination = Join-Path $testRoot 'destination'
    [IO.Directory]::CreateDirectory((Join-Path $source 'nested')) | Out-Null
    [IO.Directory]::CreateDirectory($destination) | Out-Null
    [IO.File]::WriteAllText((Join-Path $source 'plain.txt'), "plain`n",
        [Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $source 'literal[1].txt'), "literal`n",
        [Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $source 'nested\value.txt'), "nested`n",
        [Text.UTF8Encoding]::new($false))
    try {
        $binding = Copy-PristineTree $source $destination
        if ($binding.FileCount -ne 3 -or
            -not (Test-Path -LiteralPath (Join-Path $destination 'literal[1].txt') -PathType Leaf)) {
            throw 'literal-path copy regression failed'
        }
        $repeatRejected = $false
        try { Copy-PristineTree $source $destination | Out-Null } catch { $repeatRejected = $true }
        if (-not $repeatRejected) { throw 'non-empty destination was accepted' }
        [pscustomobject]@{
            schema_version = 1
            copied_file_count = $binding.FileCount
            literal_bracket_name = 'PASS'
            nested_tree = 'PASS'
            digest_binding = 'PASS'
            repeat_copy_rejected = $true
            attempt_started = $false
        } | ConvertTo-Json
    } finally {
        $resolved = [IO.Path]::GetFullPath($testRoot)
        if (-not $resolved.StartsWith($runtimePrefix, [StringComparison]::OrdinalIgnoreCase) -or
            -not [IO.Path]::GetFileName($resolved).StartsWith(
                '.wfs20-data-copy-selftest-', [StringComparison]::Ordinal)) {
            throw 'self-test cleanup boundary is invalid'
        }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }
if (-not $Apply) { throw 'Use -SelfTest or explicitly authorize data initialization with -Apply' }
$result = Copy-PristineTree $SourceDirectory $DestinationDirectory
if ($Wmts10Profile) {
    if ($AttemptNumber -eq 0) {
        throw 'AttemptNumber is required for the WMTS 1.0 profile'
    }
    $expected = [IO.Path]::GetFullPath((Join-Path $runtimeRoot (
                "wfs20-cite-attempt-$AttemptNumber/official-combined/data_dir"
            )))
    if ([IO.Path]::GetFullPath($DestinationDirectory) -cne $expected) {
        throw 'WMTS data destination is not bound to the requested attempt'
    }
    & pwsh -NoProfile -File (
        Join-Path $PSScriptRoot 'materialize-wmts10-cite-dimensions.ps1'
    ) -AttemptNumber $AttemptNumber -LayerName 'sf:PrimitiveGeoFeature' -Apply
    if ($LASTEXITCODE -ne 0) {
        throw 'WMTS dimension materialization failed'
    }
    $profileBinding = Get-TreeDigest $expected
    $dimensionRelativePath = 'tastegeo-wmts-dimensions.json'
    $copiedTreeAfterMaterialization = Get-TreeDigest $expected $dimensionRelativePath
    if ($profileBinding.FileCount -ne ($result.FileCount + 1) -or
        $copiedTreeAfterMaterialization.FileCount -ne $result.FileCount -or
        $copiedTreeAfterMaterialization.Digest -cne $result.Digest -or
        -not (Test-Path -LiteralPath (Join-Path $expected $dimensionRelativePath) -PathType Leaf)) {
        throw 'WMTS profile changed the bounded data file cardinality'
    }
}
Write-Output 'WFS20_PRISTINE_DATA_COPY=PASS'
Write-Output "WFS20_PRISTINE_DATA_FILE_COUNT=$($result.FileCount)"
if ($Wmts10Profile) {
    Write-Output 'WMTS10_CITE_DATA_MATERIALIZATION=PASS'
    Write-Output "WMTS10_CITE_DATA_FILE_COUNT=$($profileBinding.FileCount)"
    Write-Output "WMTS10_CITE_DATA_SHA256=$($profileBinding.Digest)"
}

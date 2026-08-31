param(
    [string]$TargetSourceDirectory,
    [string]$ArtifactSourceDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = Split-Path -Parent $PSScriptRoot
$runtime = [IO.Path]::GetFullPath((Join-Path $rust '.runtime'))
$policyPath = Join-Path $rust 'docs\ogc-cite-wmts10-runner-artifact-policy.json'

function Get-Policy {
    $policy = Get-Content -LiteralPath $policyPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ([int]$policy.schema_version -ne 1 -or
        [string]$policy.suite_id -cne 'ets-wmts10' -or
        [string]$policy.suite_commit -notmatch '^[0-9a-f]{40}$' -or
        [string]$policy.teamengine_commit -notmatch '^[0-9a-f]{40}$' -or
        @($policy.artifacts).Count -ne 5) {
        throw 'WMTS runner artifact policy is invalid'
    }
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($artifact in @($policy.artifacts)) {
        if ([string]$artifact.relative_path -notmatch '^sources/(ets-wmts10|teamengine)/[A-Za-z0-9._/-]+\.zip$' -or
            [string]$artifact.relative_path -match '(^|/)\.\.(/|$)' -or
            [string]$artifact.sha256 -notmatch '^[0-9a-f]{64}$' -or
            -not $seen.Add([string]$artifact.relative_path)) {
            throw 'WMTS runner artifact contract is invalid or duplicated'
        }
    }
    $policy
}

function Get-RuntimeDirectory([string]$Path, [string]$Kind) {
    if ([string]::IsNullOrWhiteSpace($Path) -or -not [IO.Path]::IsPathFullyQualified($Path)) {
        throw "$Kind is invalid"
    }
    $full = [IO.Path]::GetFullPath($Path)
    $prefix = $runtime.TrimEnd([IO.Path]::DirectorySeparatorChar) +
        [IO.Path]::DirectorySeparatorChar
    if (-not $full.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "$Kind escaped the runtime root"
    }
    $item = Get-Item -LiteralPath $full -Force
    if (-not $item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "$Kind is linked or invalid"
    }
    $item.FullName
}

function Get-SourceIdentity([string]$Root) {
    $manifestPath = Join-Path $Root 'ogc-cite-runner-source-manifest.json'
    $manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $wmts = @($manifest.repositories | Where-Object repository_id -CEQ 'ets-wmts10')
    $teamengine = @($manifest.repositories | Where-Object repository_id -CEQ 'teamengine')
    if ($wmts.Count -ne 1 -or $teamengine.Count -ne 1) {
        throw 'WMTS runner source manifest identity is incomplete'
    }
    [pscustomobject]@{
        WmtsCommit = [string]$wmts[0].commit
        TeamengineCommit = [string]$teamengine[0].commit
    }
}

$policy = Get-Policy
if ($SelfTest) {
    Write-Output 'WMTS10_CITE_RUNNER_ARTIFACT_POLICY=PASS'
    exit 0
}

$target = Get-RuntimeDirectory $TargetSourceDirectory 'target source directory'
$source = Get-RuntimeDirectory $ArtifactSourceDirectory 'artifact source directory'
if ($target.Equals($source, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'artifact source and target must differ'
}
$targetIdentity = Get-SourceIdentity $target
$sourceIdentity = Get-SourceIdentity $source
foreach ($identity in @($targetIdentity, $sourceIdentity)) {
    if ($identity.WmtsCommit -cne [string]$policy.suite_commit -or
        $identity.TeamengineCommit -cne [string]$policy.teamengine_commit) {
        throw 'WMTS runner source identity does not match the artifact policy'
    }
}

$records = [Collections.Generic.List[object]]::new()
foreach ($artifact in @($policy.artifacts)) {
    $relative = ([string]$artifact.relative_path).Replace('/', [IO.Path]::DirectorySeparatorChar)
    $sourcePath = [IO.Path]::GetFullPath((Join-Path $source $relative))
    $targetPath = [IO.Path]::GetFullPath((Join-Path $target $relative))
    if (-not (Test-Path -LiteralPath $sourcePath -PathType Leaf) -or
        (Test-Path -LiteralPath $targetPath)) {
        throw 'WMTS runner artifact source is missing or target already exists'
    }
    $sourceHash = (Get-FileHash -LiteralPath $sourcePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($sourceHash -cne [string]$artifact.sha256) {
        throw 'WMTS runner artifact source digest mismatch'
    }
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($targetPath)) | Out-Null
    Copy-Item -LiteralPath $sourcePath -Destination $targetPath
    $targetHash = (Get-FileHash -LiteralPath $targetPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($targetHash -cne $sourceHash) { throw 'WMTS runner artifact copy digest mismatch' }
    $records.Add([ordered]@{
            relative_path = [string]$artifact.relative_path
            sha256 = $targetHash
            bytes = (Get-Item -LiteralPath $targetPath).Length
        })
}

$result = [ordered]@{
    schema_version = 1
    suite_id = 'ets-wmts10'
    suite_commit = [string]$policy.suite_commit
    teamengine_commit = [string]$policy.teamengine_commit
    artifact_count = $records.Count
    artifacts = @($records)
}
$manifestPath = Join-Path $target 'wmts10-runner-artifact-manifest.json'
$stream = [IO.File]::Open($manifestPath, [IO.FileMode]::CreateNew,
    [IO.FileAccess]::Write, [IO.FileShare]::None)
try {
    $bytes = [Text.Encoding]::UTF8.GetBytes((($result | ConvertTo-Json -Depth 5) -replace "`r", '') + "`n")
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Flush($true)
} finally { $stream.Dispose() }

Write-Output 'WMTS10_CITE_RUNNER_ARTIFACT_COUNT=5'
Write-Output 'WMTS10_CITE_RUNNER_ARTIFACT_MATERIALIZATION=PASS'

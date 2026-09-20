[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateRange(1, 99)] [int]$AttemptNumber,
    [Parameter(Mandatory)] [string]$CandidateBinary,
    [Parameter(Mandatory)] [ValidatePattern('^[0-9a-f]{64}$')]
    [string]$ExpectedCandidateSha256,
    [Parameter(Mandatory)] [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [Parameter(Mandatory)] [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedQualificationCommit,
    [string]$SourceBoundBuildBinding,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$attempt = [IO.Path]::GetFullPath((Join-Path $root ".runtime\wfs20-cite-attempt-$AttemptNumber"))
$destination = Join-Path $attempt 'candidate\bin\tastegeo-server.exe'
$evidence = Join-Path $attempt 'candidate\evidence'
$bindingPath = Join-Path $evidence 'prebuilt-candidate-binding.json'
$markerPath = Join-Path $evidence 'prebuilt-candidate-admitted.marker'
$assessmentPath = Join-Path $root 'docs\evidence\exact-v0.1.3-ogc-binding-assessment.json'

function Get-RegularFile(
    [string]$Path,
    [long]$MaximumBytes,
    [string]$Label,
    [bool]$AllowHardLink = $false
) {
    $item = Get-Item -LiteralPath ([IO.Path]::GetFullPath($Path)) -Force
    $invalidLink = $item.LinkType -and -not (
        $AllowHardLink -and [string]$item.LinkType -ceq 'HardLink'
    )
    if ($item.PSIsContainer -or $invalidLink -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Label is not a bounded regular file"
    }
    $item
}

function Write-NewUtf8([string]$Path, [string]$Text) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($Text)
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew,
            [IO.FileAccess]::Write, [IO.FileShare]::None)
        try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
        finally { $stream.Dispose() }
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

if ($SelfTest) {
    if (-not (Test-Path -LiteralPath $assessmentPath -PathType Leaf)) {
        throw 'exact candidate assessment is missing'
    }
    Write-Output 'EXACT_V013_OGC_PREBUILT_CANDIDATE_SELF_TEST=PASS'
    exit 0
}
if (-not $Apply) { throw 'Explicitly authorize prebuilt candidate admission with -Apply' }

$head = (& git -C $root rev-parse HEAD 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedQualificationCommit) {
    throw 'qualification revision differs from the expected commit'
}
& git -C $root diff --quiet --exit-code HEAD --
if ($LASTEXITCODE -ne 0) { throw 'qualification source has tracked changes' }
& git -C $root diff --cached --quiet --exit-code HEAD --
if ($LASTEXITCODE -ne 0) { throw 'qualification source has staged changes' }
$candidateObject = (& git -C $root cat-file -t $ExpectedSourceCommit 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $candidateObject -cne 'commit') {
    throw 'candidate source commit is unavailable'
}

if ([string]::IsNullOrWhiteSpace($SourceBoundBuildBinding)) {
    $assessment = Get-Content -LiteralPath $assessmentPath -Raw -Encoding UTF8 |
        ConvertFrom-Json -Depth 32
    if ([string]$assessment.release_revision -cne $ExpectedSourceCommit -or
        [string]$assessment.exact_candidate.binary_sha256 -cne $ExpectedCandidateSha256 -or
        [string]$assessment.decision -cne 'rerun-required') {
        throw 'exact candidate assessment does not match the requested binary'
    }
} else {
    $buildBindingItem = Get-RegularFile $SourceBoundBuildBinding 1MB `
        'source-bound candidate build binding'
    $buildBinding = Get-Content -LiteralPath $buildBindingItem.FullName -Raw -Encoding UTF8 |
        ConvertFrom-Json -Depth 16
    if ([int]$buildBinding.schema_version -ne 1 -or
        [string]$buildBinding.profile -cne 'exact-v0.1.3-ogc-source-bound' -or
        [string]$buildBinding.source_commit -cne $ExpectedSourceCommit -or
        [string]$buildBinding.candidate_binary_sha256 -cne $ExpectedCandidateSha256 -or
        [int]$buildBinding.build_count -ne 1 -or
        -not [bool]$buildBinding.source_unchanged_after_build -or
        [bool]$buildBinding.release_evidence) {
        throw 'source-bound candidate build binding does not match the requested binary'
    }
}

$attemptItem = Get-Item -LiteralPath $attempt -Force
$evidenceItem = Get-Item -LiteralPath $evidence -Force
foreach ($item in @($attemptItem, $evidenceItem)) {
    if (-not $item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'prebuilt candidate attempt boundary is invalid'
    }
}
foreach ($path in @($destination, $bindingPath, $markerPath)) {
    if (Test-Path -LiteralPath $path) { throw 'prebuilt candidate admission is not zero-state' }
}

$source = Get-RegularFile $CandidateBinary 1GB 'exact candidate binary' `
    (-not [string]::IsNullOrWhiteSpace($SourceBoundBuildBinding))
$sourceDigest = (Get-FileHash -LiteralPath $source.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
if ($sourceDigest -cne $ExpectedCandidateSha256) {
    throw 'exact candidate binary digest differs from the expected digest'
}
Copy-Item -LiteralPath $source.FullName -Destination $destination
$copied = Get-RegularFile $destination 1GB 'attempt-local exact candidate binary'
$copiedDigest = (Get-FileHash -LiteralPath $copied.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
if ($copiedDigest -cne $ExpectedCandidateSha256 -or $copied.Length -ne $source.Length) {
    throw 'attempt-local exact candidate copy is not byte-identical'
}

$binding = [ordered]@{
    schema_version = 1
    profile = if ([string]::IsNullOrWhiteSpace($SourceBoundBuildBinding)) {
        'exact-v0.1.3-ogc-prebuilt-release'
    } else {
        'exact-v0.1.3-ogc-source-bound-prebuilt-execution'
    }
    attempt = $AttemptNumber
    candidate_source_commit = $ExpectedSourceCommit
    qualification_commit = $ExpectedQualificationCommit
    candidate_binary_sha256 = $copiedDigest
    candidate_binary_bytes = [long]$copied.Length
    execution_mode = 'prebuilt-release'
    application_rebuilt = $false
    release_evidence = $false
}
Write-NewUtf8 $bindingPath ((($binding | ConvertTo-Json -Depth 6) -replace "`r", '') + "`n")
Write-NewUtf8 $markerPath ([DateTime]::UtcNow.ToString('O') + "`n")

Write-Output 'EXACT_V013_OGC_PREBUILT_CANDIDATE=PASS'
Write-Output 'EXACT_V013_OGC_APPLICATION_REBUILT=FALSE'

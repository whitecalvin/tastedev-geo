[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateRange(1, 99)] [int]$AttemptNumber,
    [Parameter(Mandatory)] [string]$HarnessRoot,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$rust = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtime = Join-Path $rust '.runtime'
$source = Join-Path $runtime 'ogc-cite-runner-sources-5014b21-r4'
$attempt = Join-Path $runtime "wfs20-cite-attempt-$AttemptNumber"
$destination = Join-Path $attempt 'runner-sources'
$statePath = Join-Path $attempt 'harness-injection-state.json'
$harness = [IO.Path]::GetFullPath($HarnessRoot)
$manifestPath = Join-Path $harness 'wfs20-1.43-rfc3339-patch-manifest.json'

function Get-Sha256([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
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

foreach ($directory in @($source, $attempt, $harness)) {
    $item = Get-Item -LiteralPath $directory -Force
    if (-not $item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'Runner harness directory boundary is invalid'
    }
}
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 16
if ([string]$manifest.policy_id -cne 'wfs20-1.43-rfc3339-dom-lock-response-v3' -or
    [string]$manifest.validation -cne 'PASS' -or
    [int]$manifest.build.invocation_count -ne 1 -or
    [bool]$manifest.release_eligible -or [bool]$manifest.attempt_18_executed) {
    throw 'Runner harness manifest is not the approved v3 artifact'
}
$artifact = Join-Path $harness ([string]$manifest.build.artifact)
if (('sha256:' + (Get-Sha256 $artifact)) -cne [string]$manifest.build.artifact_sha256) {
    throw 'Runner harness artifact digest is invalid'
}

if ($SelfTest) {
    [pscustomobject]@{
        schema_version = 1
        attempt = $AttemptNumber
        v3_manifest = 'PASS'
        artifact_digest = 'PASS'
        runner_started = $false
    } | ConvertTo-Json
    exit 0
}
if (-not $Apply) { throw 'Use -SelfTest or explicitly authorize preparation with -Apply' }
if ((Test-Path -LiteralPath $destination) -or (Test-Path -LiteralPath $statePath)) {
    throw 'Attempt-local runner harness already exists'
}

Copy-Item -LiteralPath $source -Destination $destination -Recurse
$dependencies = Join-Path $destination 'sources\ets-wfs20\target\ets-wfs20-1.43-deps.zip'
$originalDigest = Get-Sha256 $dependencies
$archive = [IO.Compression.ZipFile]::Open($dependencies, [IO.Compression.ZipArchiveMode]::Update)
try {
    $matches = @($archive.Entries | Where-Object {
            $_.FullName -ceq 'ets-wfs20-1.43.jar'
        })
    if ($matches.Count -ne 1) { throw 'Runner dependency archive entry is ambiguous' }
    $matches[0].Delete()
    $entry = $archive.CreateEntry('ets-wfs20-1.43.jar',
        [IO.Compression.CompressionLevel]::Optimal)
    $input = [IO.File]::OpenRead($artifact)
    $output = $entry.Open()
    try { $input.CopyTo($output) }
    finally { $output.Dispose(); $input.Dispose() }
} finally {
    $archive.Dispose()
}

$archive = [IO.Compression.ZipFile]::OpenRead($dependencies)
try {
    $matches = @($archive.Entries | Where-Object {
            $_.FullName -ceq 'ets-wfs20-1.43.jar'
        })
    if ($matches.Count -ne 1 -or $matches[0].Length -ne (Get-Item $artifact).Length) {
        throw 'Injected runner dependency entry is invalid'
    }
    $entryStream = $matches[0].Open()
    try {
        $hash = [Security.Cryptography.SHA256]::Create()
        try {
            $entryDigest = [Convert]::ToHexString($hash.ComputeHash($entryStream)).ToLowerInvariant()
        } finally { $hash.Dispose() }
    } finally { $entryStream.Dispose() }
} finally { $archive.Dispose() }
$artifactDigest = Get-Sha256 $artifact
if ($entryDigest -cne $artifactDigest) { throw 'Injected runner artifact digest changed' }

$state = [ordered]@{
    schema_version = 1
    attempt = $AttemptNumber
    policy_id = [string]$manifest.policy_id
    manifest_sha256 = 'sha256:' + (Get-Sha256 $manifestPath)
    original_zip_sha256 = 'sha256:' + $originalDigest
    artifact_sha256 = 'sha256:' + $artifactDigest
    entry_sha256 = 'sha256:' + $entryDigest
    patched_zip_sha256 = 'sha256:' + (Get-Sha256 $dependencies)
    replacement_count = 1
    official_suite_executed = $false
}
Write-NewUtf8 $statePath ((($state | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n")

Write-Output "ATTEMPT${AttemptNumber}_HARNESS_POLICY=PASS"
Write-Output "ATTEMPT${AttemptNumber}_HARNESS_REPLACEMENT_COUNT=1"
Write-Output "ATTEMPT${AttemptNumber}_OFFICIAL_SUITE_EXECUTED=FALSE"

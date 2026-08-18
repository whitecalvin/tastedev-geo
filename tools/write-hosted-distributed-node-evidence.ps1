param(
    [Parameter(Mandatory)]
    [ValidatePattern('^node-[a-z0-9]+$')]
    [string]$NodeId,
    [Parameter(Mandatory)] [string]$RuntimeArchive,
    [Parameter(Mandatory)] [string]$BuildEvidenceDirectory,
    [Parameter(Mandatory)] [string]$OutputDirectory,
    [ValidateRange(4, 1024)] [int]$ReadOnlyRequestCount = 4
)

$ErrorActionPreference = 'Stop'

function Get-Sha256Text {
    param([Parameter(Mandatory)] [string]$Text)
    $bytes = [Text.Encoding]::UTF8.GetBytes($Text)
    try {
        'sha256:' + [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Get-RequiredEnvironment {
    param([Parameter(Mandatory)] [string]$Name, [Parameter(Mandatory)] [string]$Pattern)
    $value = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if ([string]::IsNullOrWhiteSpace($value) -or $value -notmatch $Pattern) {
        throw 'hosted node environment identity is invalid'
    }
    $value
}

if (-not (Test-Path -LiteralPath $RuntimeArchive -PathType Leaf)) {
    throw 'runtime archive is missing'
}
$archive = Get-Item -LiteralPath $RuntimeArchive -Force
if ($archive.PSIsContainer -or $null -ne $archive.LinkType -or $archive.Length -le 0 -or $archive.Length -gt 1GB) {
    throw 'runtime archive is invalid'
}
$evidencePath = Join-Path $BuildEvidenceDirectory 'network-isolated-build.json'
if (-not (Test-Path -LiteralPath $evidencePath -PathType Leaf)) {
    throw 'network-isolated evidence is missing'
}
$evidenceItem = Get-Item -LiteralPath $evidencePath -Force
if ($evidenceItem.PSIsContainer -or $null -ne $evidenceItem.LinkType -or
    $evidenceItem.Length -le 0 -or $evidenceItem.Length -gt 1MB) {
    throw 'network-isolated evidence is invalid'
}
$evidence = Get-Content -LiteralPath $evidenceItem.FullName -Raw | ConvertFrom-Json -Depth 32
$sourceCommit = Get-RequiredEnvironment GITHUB_SHA '^[0-9a-f]{40}$'
$runId = Get-RequiredEnvironment GITHUB_RUN_ID '^[1-9][0-9]{0,19}$'
$runAttempt = Get-RequiredEnvironment GITHUB_RUN_ATTEMPT '^[1-9][0-9]{0,9}$'
$job = Get-RequiredEnvironment GITHUB_JOB '^[A-Za-z0-9_-]{1,100}$'
$runnerName = Get-RequiredEnvironment RUNNER_NAME '^[A-Za-z0-9 ._-]{1,256}$'
$runnerTrackingId = Get-RequiredEnvironment RUNNER_TRACKING_ID '^[A-Za-z0-9_-]{8,128}$'
$runnerOs = Get-RequiredEnvironment RUNNER_OS '^[A-Za-z0-9_.-]{1,32}$'
$runnerArch = Get-RequiredEnvironment RUNNER_ARCH '^[A-Za-z0-9_.-]{1,32}$'
if ($evidence.schema_version -ne 3 -or $evidence.source_commit -cne $sourceCommit -or
    $evidence.runtime_image_id -notmatch '^sha256:[a-f0-9]{64}$' -or
    $evidence.runtime_archive_sha256 -notmatch '^[a-f0-9]{64}$' -or
    $evidence.runtime_non_root -ne $true -or $evidence.runtime_network_disabled -ne $true -or
    $evidence.runtime_read_only -ne $true -or $evidence.runtime_health_passed -ne $true -or
    $evidence.runtime_sigterm_exit_code -ne 0) {
    throw 'network-isolated evidence does not satisfy the node contract'
}
$archiveDigest = (Get-FileHash -LiteralPath $archive.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
if ($archiveDigest -cne [string]$evidence.runtime_archive_sha256) {
    throw 'runtime archive identity differs from build evidence'
}

$runnerInstanceDigest = Get-Sha256Text "$runId`n$runAttempt`n$job`n$runnerName`n$runnerTrackingId`n$runnerOs`n$runnerArch"
$environmentDigest = Get-Sha256Text "$sourceCommit`n$($evidence.runtime_image_id)`n$NodeId`n$runnerInstanceDigest`n$runnerOs`n$runnerArch"
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'node evidence output already exists' }
[IO.Directory]::CreateDirectory($output) | Out-Null

[ordered]@{
    schema_version            = 1
    source_revision           = $sourceCommit
    candidate_image_digest    = [string]$evidence.runtime_image_id
    runtime_archive_digest    = "sha256:$archiveDigest"
    node_id                   = $NodeId
    environment_digest        = $environmentDigest
    runner_instance_digest    = $runnerInstanceDigest
    workflow_run_id           = [uint64]$runId
    workflow_run_attempt      = [uint32]$runAttempt
    runtime_non_root          = $true
    runtime_read_only         = $true
    runtime_network_disabled  = $true
    runtime_health_passed     = $true
    runtime_sigterm_exit_code = 0
    read_only_request_count   = $ReadOnlyRequestCount
} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $output 'node-evidence.json') -Encoding utf8NoBOM

Write-Output 'HOSTED_DISTRIBUTED_NODE_EVIDENCE_COUNT=1'
Write-Output 'HOSTED_DISTRIBUTED_NODE_EVIDENCE_GATE=PASS'

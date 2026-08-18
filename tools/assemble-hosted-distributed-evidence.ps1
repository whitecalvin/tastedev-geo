param(
    [Parameter(Mandatory)] [string]$InputRoot,
    [Parameter(Mandatory)] [string]$OutputDirectory,
    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit
)

$ErrorActionPreference = 'Stop'
$maximumNodeEvidenceBytes = 1MB

function Get-Digest {
    param([Parameter(Mandatory)] [string]$Path)
    'sha256:' + (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Write-CanonicalJson {
    param(
        [Parameter(Mandatory)] $Value,
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [int]$Depth
    )
    $json = ($Value | ConvertTo-Json -Depth $Depth) -replace "`r", ''
    [IO.File]::WriteAllText($Path, $json + "`n", [Text.UTF8Encoding]::new($false))
}

function Assert-ExactProperties {
    param([Parameter(Mandatory)] $Value, [Parameter(Mandatory)] [string[]]$Expected)
    $actual = @($Value.PSObject.Properties.Name | Sort-Object)
    $wanted = @($Expected | Sort-Object)
    if (@(Compare-Object $actual $wanted -SyncWindow 0).Count -ne 0) {
        throw 'distributed node evidence shape is invalid'
    }
}

$files = @(Get-ChildItem -LiteralPath $InputRoot -Recurse -Filter 'node-evidence.json' -File)
if ($files.Count -ne 2) { throw 'exactly two hosted node evidence files are required' }
$nodes = @()
foreach ($file in $files) {
    if ($null -ne $file.LinkType -or $file.Length -le 0 -or $file.Length -gt $maximumNodeEvidenceBytes) {
        throw 'distributed node evidence file is invalid'
    }
    $node = Get-Content -LiteralPath $file.FullName -Raw | ConvertFrom-Json -Depth 16
    Assert-ExactProperties $node @(
        'schema_version', 'source_revision', 'candidate_image_digest', 'runtime_archive_digest',
        'node_id', 'environment_digest', 'runner_instance_digest', 'workflow_run_id',
        'workflow_run_attempt', 'runtime_non_root', 'runtime_read_only',
        'runtime_network_disabled', 'runtime_health_passed', 'runtime_sigterm_exit_code',
        'read_only_request_count')
    if ($node.schema_version -ne 1 -or $node.source_revision -cne $ExpectedSourceCommit -or
        $node.candidate_image_digest -notmatch '^sha256:[a-f0-9]{64}$' -or
        $node.runtime_archive_digest -notmatch '^sha256:[a-f0-9]{64}$' -or
        $node.node_id -notmatch '^node-[a-z0-9]+$' -or
        $node.environment_digest -notmatch '^sha256:[a-f0-9]{64}$' -or
        $node.runner_instance_digest -notmatch '^sha256:[a-f0-9]{64}$' -or
        [uint64]$node.workflow_run_id -eq 0 -or [uint32]$node.workflow_run_attempt -eq 0 -or
        $node.runtime_non_root -ne $true -or $node.runtime_read_only -ne $true -or
        $node.runtime_network_disabled -ne $true -or $node.runtime_health_passed -ne $true -or
        $node.runtime_sigterm_exit_code -ne 0 -or
        [uint32]$node.read_only_request_count -lt 4 -or [uint32]$node.read_only_request_count -gt 1024) {
        throw 'distributed node evidence values are invalid'
    }
    $manifest = Join-Path $file.DirectoryName 'node-attestations\subject-manifest.json'
    $bundle = Join-Path $file.DirectoryName 'node-attestations\subject-manifest.sigstore.json'
    if (-not (Test-Path -LiteralPath $manifest -PathType Leaf) -or
        -not (Test-Path -LiteralPath $bundle -PathType Leaf)) {
        throw 'distributed node attestation artifact is missing'
    }
    $manifestItem = Get-Item -LiteralPath $manifest -Force
    $bundleItem = Get-Item -LiteralPath $bundle -Force
    if ($manifestItem.PSIsContainer -or $bundleItem.PSIsContainer -or
        $null -ne $manifestItem.LinkType -or $null -ne $bundleItem.LinkType -or
        $manifestItem.Length -le 0 -or $manifestItem.Length -gt 1MB -or
        $bundleItem.Length -le 0 -or $bundleItem.Length -gt 8MB) {
        throw 'distributed node attestation artifact is invalid'
    }
    $signatureManifest = Get-Content -LiteralPath $manifestItem.FullName -Raw | ConvertFrom-Json -Depth 16
    $subjects = @($signatureManifest.subjects)
    $nodeDigest = Get-Digest $file.FullName
    if ($signatureManifest.schema_version -ne 1 -or
        $signatureManifest.source_commit -cne $ExpectedSourceCommit -or
        $subjects.Count -ne 1 -or $subjects[0].sha256 -cne $nodeDigest.Substring(7) -or
        [uint64]$subjects[0].bytes -ne [uint64]$file.Length -or
        [string]$subjects[0].path -notmatch '(^|/)node-evidence\.json$') {
        throw 'distributed node signature manifest binding is invalid'
    }
    $nodes += [pscustomobject]@{
        evidence = $node
        evidence_digest = $nodeDigest
        signature_manifest_digest = Get-Digest $manifestItem.FullName
        signature_bundle_digest = Get-Digest $bundleItem.FullName
    }
}

$nodeIds = @($nodes.evidence.node_id | Sort-Object -Unique)
$environmentDigests = @($nodes.evidence.environment_digest | Sort-Object -Unique)
$runnerDigests = @($nodes.evidence.runner_instance_digest | Sort-Object -Unique)
$sourceRevisions = @($nodes.evidence.source_revision | Sort-Object -Unique)
$imageDigests = @($nodes.evidence.candidate_image_digest | Sort-Object -Unique)
$archiveDigests = @($nodes.evidence.runtime_archive_digest | Sort-Object -Unique)
$runIds = @($nodes.evidence.workflow_run_id | Sort-Object -Unique)
$attempts = @($nodes.evidence.workflow_run_attempt | Sort-Object -Unique)
if ($nodeIds.Count -ne 2 -or $environmentDigests.Count -ne 2 -or $runnerDigests.Count -ne 2 -or
    $sourceRevisions.Count -ne 1 -or $imageDigests.Count -ne 1 -or $archiveDigests.Count -ne 1 -or
    $runIds.Count -ne 1 -or $attempts.Count -ne 1) {
    throw 'hosted node independence or common identity binding is invalid'
}

$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'distributed aggregate output already exists' }
[IO.Directory]::CreateDirectory($output) | Out-Null
$orderedNodes = @($nodes | Sort-Object { $_.evidence.node_id })
$rawPath = Join-Path $output 'distributed-runtime-evidence.json'
$rawEvidence = [ordered]@{
    schema_version         = 1
    source_revision        = $sourceRevisions[0]
    candidate_image_digest = $imageDigests[0]
    runtime_archive_digest = $archiveDigests[0]
    workflow_run_id        = [uint64]$runIds[0]
    workflow_run_attempt   = [uint32]$attempts[0]
    independent_node_count = 2
    nodes                  = @($orderedNodes | ForEach-Object {
            [ordered]@{
                node_id                   = $_.evidence.node_id
                environment_digest        = $_.evidence.environment_digest
                node_evidence_digest      = $_.evidence_digest
                signature_manifest_digest = $_.signature_manifest_digest
                signature_bundle_digest   = $_.signature_bundle_digest
                read_only_request_count   = [uint32]$_.evidence.read_only_request_count
            }
        })
}
Write-CanonicalJson -Value $rawEvidence -Path $rawPath -Depth 12
$rawDigest = Get-Digest $rawPath
$bindingFragment = [ordered]@{
    source_revision        = $sourceRevisions[0]
    candidate_image_digest = $imageDigests[0]
    evidence_digest        = $rawDigest
    nodes                  = @($orderedNodes | ForEach-Object {
            [ordered]@{
                node_id            = $_.evidence.node_id
                environment_digest = $_.evidence.environment_digest
            }
        })
}
Write-CanonicalJson -Value $bindingFragment `
    -Path (Join-Path $output 'distributed-binding-fragment.json') -Depth 8

Write-Output 'HOSTED_DISTRIBUTED_NODE_COUNT=2'
Write-Output 'HOSTED_DISTRIBUTED_EVIDENCE_GATE=PASS'

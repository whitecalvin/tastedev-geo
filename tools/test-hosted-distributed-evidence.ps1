$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$workflowPath = Join-Path $rust '.github\workflows\ci.yml'
$workflow = Get-Content -LiteralPath $workflowPath -Raw
$required = @(
    '(?m)^  distributed-runtime-node:\r?$',
    '(?m)^    if: github\.event_name == ''workflow_dispatch''\r?$',
    '(?m)^      matrix:\r?\n        node_id: \[node-a, node-b\]\r?$',
    '(?m)^        uses: actions/download-artifact@d3f86a106a0bac45b974a628896c90dbdf5c8093 # v4\r?$',
    '(?m)^          runtime=\$\(docker run -d --network none --read-only ',
    '(?m)^            --cap-drop ALL --security-opt no-new-privileges ',
    '(?m)^            bash /workspace/tools/hosted-distributed-probe\.sh\r?$',
    '(?m)^        run: \./tools/write-hosted-distributed-node-evidence\.ps1 ',
    '(?m)^        run: \./tools/create-and-verify-sigstore-bundle\.ps1 .*node-evidence\.json\r?$',
    '(?m)^  distributed-runtime-aggregate:\r?$',
    '(?m)^    needs: distributed-runtime-node\r?$',
    '(?m)^        run: \./tools/verify-hosted-distributed-signatures\.ps1 ',
    '(?m)^        run: \./tools/assemble-hosted-distributed-evidence\.ps1 ',
    '(?m)^          name: distributed-runtime-evidence\r?$'
)
foreach ($pattern in $required) {
    if ($workflow -notmatch $pattern) { throw 'hosted distributed workflow policy drift detected' }
}
if (@([regex]::Matches($workflow, '(?m)^        node_id: \[node-a, node-b\]\r?$')).Count -ne 1) {
    throw 'hosted distributed node matrix cardinality changed'
}

$temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
$saved = @{}
$environmentNames = @(
    'GITHUB_SHA', 'GITHUB_RUN_ID', 'GITHUB_RUN_ATTEMPT', 'GITHUB_JOB', 'RUNNER_NAME',
    'RUNNER_TRACKING_ID', 'RUNNER_OS', 'RUNNER_ARCH')
foreach ($name in $environmentNames) { $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
try {
    $source = 'a' * 40
    $image = 'b' * 64
    $archiveHash = 'c' * 64
    $archive = Join-Path $temporaryRoot 'runtime.tar'
    [IO.File]::WriteAllText($archive, 'bounded-runtime-archive')
    $archiveHash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    $build = Join-Path $temporaryRoot 'build'
    [IO.Directory]::CreateDirectory($build) | Out-Null
    [ordered]@{
        schema_version = 3; source_commit = $source; runtime_image_id = "sha256:$image"
        runtime_archive_sha256 = $archiveHash; runtime_non_root = $true
        runtime_network_disabled = $true; runtime_read_only = $true
        runtime_health_passed = $true; runtime_sigterm_exit_code = 0
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $build 'network-isolated-build.json') -Encoding utf8NoBOM
    [Environment]::SetEnvironmentVariable('GITHUB_SHA', $source, 'Process')
    [Environment]::SetEnvironmentVariable('GITHUB_RUN_ID', '42', 'Process')
    [Environment]::SetEnvironmentVariable('GITHUB_RUN_ATTEMPT', '1', 'Process')
    [Environment]::SetEnvironmentVariable('GITHUB_JOB', 'distributed-runtime-node', 'Process')
    [Environment]::SetEnvironmentVariable('RUNNER_OS', 'Linux', 'Process')
    [Environment]::SetEnvironmentVariable('RUNNER_ARCH', 'X64', 'Process')
    foreach ($nodeId in @('node-a', 'node-b')) {
        [Environment]::SetEnvironmentVariable('RUNNER_NAME', "runner-$nodeId", 'Process')
        [Environment]::SetEnvironmentVariable('RUNNER_TRACKING_ID', "tracking-$nodeId", 'Process')
        $nodeRoot = Join-Path $temporaryRoot "distributed-$nodeId"
        & (Join-Path $PSScriptRoot 'write-hosted-distributed-node-evidence.ps1') -NodeId $nodeId `
            -RuntimeArchive $archive -BuildEvidenceDirectory $build -OutputDirectory $nodeRoot *> $null
        $attestation = Join-Path $nodeRoot 'node-attestations'
        [IO.Directory]::CreateDirectory($attestation) | Out-Null
        $nodeFile = Join-Path $nodeRoot 'node-evidence.json'
        [ordered]@{
            schema_version = 1; source_commit = $source; repository = 'example/TasteGeo'
            workflow_ref = 'example/TasteGeo/.github/workflows/ci.yml@refs/heads/main'
            subjects = @([ordered]@{
                    path = 'target/distributed-node/node-evidence.json'
                    sha256 = (Get-FileHash -LiteralPath $nodeFile -Algorithm SHA256).Hash.ToLowerInvariant()
                    bytes = (Get-Item -LiteralPath $nodeFile).Length
                })
        } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $attestation 'subject-manifest.json') -Encoding utf8NoBOM
        Set-Content -LiteralPath (Join-Path $attestation 'subject-manifest.sigstore.json') -Value '{"bounded":true}' -Encoding utf8NoBOM
    }
    $aggregate = Join-Path $temporaryRoot 'aggregate'
    & (Join-Path $PSScriptRoot 'assemble-hosted-distributed-evidence.ps1') `
        -InputRoot $temporaryRoot -OutputDirectory $aggregate -ExpectedSourceCommit $source *> $null
    $aggregatePaths = @(
        (Join-Path $aggregate 'distributed-runtime-evidence.json'),
        (Join-Path $aggregate 'distributed-binding-fragment.json')
    )
    foreach ($aggregatePath in $aggregatePaths) {
        $bytes = [IO.File]::ReadAllBytes($aggregatePath)
        if ($bytes.Length -eq 0 -or $bytes[-1] -ne 10 -or $bytes -contains 13) {
            throw 'hosted distributed aggregate JSON is not canonical UTF-8/LF'
        }
    }
    $binding = Get-Content -LiteralPath $aggregatePaths[1] -Raw | ConvertFrom-Json
    if ($binding.nodes.Count -ne 2 -or $binding.evidence_digest -notmatch '^sha256:[a-f0-9]{64}$') {
        throw 'hosted distributed aggregate self-test failed'
    }
    $nodeBPath = Join-Path $temporaryRoot 'distributed-node-b\node-evidence.json'
    $nodeA = Get-Content -LiteralPath (Join-Path $temporaryRoot 'distributed-node-a\node-evidence.json') -Raw | ConvertFrom-Json
    $nodeB = Get-Content -LiteralPath $nodeBPath -Raw | ConvertFrom-Json
    $nodeB.runner_instance_digest = $nodeA.runner_instance_digest
    $nodeB | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $nodeBPath -Encoding utf8NoBOM
    $nodeBManifestPath = Join-Path $temporaryRoot 'distributed-node-b\node-attestations\subject-manifest.json'
    $nodeBManifest = Get-Content -LiteralPath $nodeBManifestPath -Raw | ConvertFrom-Json
    $nodeBManifest.subjects[0].sha256 = (Get-FileHash -LiteralPath $nodeBPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $nodeBManifest.subjects[0].bytes = (Get-Item -LiteralPath $nodeBPath).Length
    $nodeBManifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $nodeBManifestPath -Encoding utf8NoBOM
    $rejected = $false
    try {
        & (Join-Path $PSScriptRoot 'assemble-hosted-distributed-evidence.ps1') `
            -InputRoot $temporaryRoot -OutputDirectory (Join-Path $temporaryRoot 'rejected') `
            -ExpectedSourceCommit $source *> $null
    } catch { $rejected = $true }
    if (-not $rejected) { throw 'duplicate hosted runner identity was accepted' }
} finally {
    foreach ($name in $environmentNames) {
        [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process')
    }
    if (Test-Path -LiteralPath $temporaryRoot) { Remove-Item -LiteralPath $temporaryRoot -Recurse -Force }
}

Write-Output 'HOSTED_DISTRIBUTED_EVIDENCE_SELF_TEST=PASS'
Write-Output 'HOSTED_DISTRIBUTED_POLICY_GATE=PASS'

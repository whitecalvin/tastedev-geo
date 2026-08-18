$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$dockerfile = Join-Path $rust 'Dockerfile'
$runtimeDockerfile = Join-Path $rust 'Dockerfile.runtime'
$workflow = Join-Path $rust '.github\workflows\ci.yml'
$expected = @(
    'FROM rust:1.88.0-bookworm@sha256:af306cfa71d987911a781c37b59d7d67d934f49684058f96cf72079c3626bfe0 AS builder',
    'FROM debian:bookworm-slim@sha256:abd67ffcfa541b485a3dff59865ab629aa048a6c613e639d36e7456b0b229241 AS runtime'
)

if (-not (Test-Path -LiteralPath $dockerfile -PathType Leaf)) {
    throw 'Dockerfile is missing'
}
if (-not (Test-Path -LiteralPath $runtimeDockerfile -PathType Leaf)) {
    throw 'runtime-only Dockerfile is missing'
}
if (-not (Test-Path -LiteralPath $workflow -PathType Leaf)) {
    throw 'CI workflow is missing'
}
$content = Get-Content -LiteralPath $dockerfile -Raw
$fromLines = @(Get-Content -LiteralPath $dockerfile | Where-Object { $_ -match '^FROM\s+' })
if ($fromLines.Count -ne $expected.Count -or
    @(Compare-Object $expected $fromLines -SyncWindow 0).Count -ne 0) {
    throw 'container base image source policy drift detected'
}
if ($content -match '(?im)^\s*#\s*syntax\s*=' -or
    $content -match '(?i)(?:^|[:@])latest(?:\s|$)' -or
    @($fromLines | Where-Object { $_ -notmatch '@sha256:[a-f0-9]{64}(?:\s|$)' }).Count -ne 0) {
    throw 'container source uses a mutable frontend or base image reference'
}
$runtimeOffset = $content.IndexOf($expected[1], [StringComparison]::Ordinal)
if ($runtimeOffset -lt 0) { throw 'container runtime stage is missing' }
$runtimeStage = $content.Substring($runtimeOffset)
if ($runtimeStage -match '(?m)^RUN\s+' -or
    $runtimeStage -notmatch '(?m)^COPY --from=builder /etc/ssl/certs/ca-certificates\.crt /etc/ssl/certs/ca-certificates\.crt\r?$' -or
    $runtimeStage -notmatch '(?m)^WORKDIR /\r?$' -or
    $runtimeStage -notmatch '(?m)^USER 10001:10001\r?$' -or
    $runtimeStage -notmatch '(?m)^HEALTHCHECK .* CMD \["/usr/local/bin/geoserver-rs", "--health-check"\]\r?$' -or
    $runtimeStage -notmatch '(?m)^ENTRYPOINT \["/usr/local/bin/geoserver-rs"\]\r?\nCMD \[\]\r?$') {
    throw 'container runtime stage violates the no-install non-root health contract'
}
Write-Output "CONTAINER_SOURCE_PIN_COUNT=$($fromLines.Count)"
Write-Output 'CONTAINER_RUNTIME_RUN_COUNT=0'
$runtimeOnly = Get-Content -LiteralPath $runtimeDockerfile -Raw
if ($runtimeOnly -notmatch ('(?m)^FROM debian:bookworm-slim@' +
        'sha256:abd67ffcfa541b485a3dff59865ab629aa048a6c613e639d36e7456b0b229241\r?$') -or
    $runtimeOnly -match '(?m)^RUN\s+' -or
    $runtimeOnly -notmatch '(?m)^COPY ca-certificates\.crt /etc/ssl/certs/ca-certificates\.crt\r?$' -or
    $runtimeOnly -notmatch '(?m)^COPY geoserver-rs /usr/local/bin/geoserver-rs\r?$' -or
    $runtimeOnly -notmatch '(?m)^WORKDIR /\r?$' -or
    $runtimeOnly -notmatch '(?m)^USER 10001:10001\r?$' -or
    $runtimeOnly -notmatch '(?m)^HEALTHCHECK .* CMD \["/usr/local/bin/geoserver-rs", "--health-check"\]\r?$' -or
    $runtimeOnly -notmatch '(?m)^ENTRYPOINT \["/usr/local/bin/geoserver-rs"\]\r?\nCMD \[\]\r?$') {
    throw 'runtime-only container source policy drift detected'
}
Write-Output 'CONTAINER_RUNTIME_ONLY_POLICY_GATE=PASS'
$workflowContent = Get-Content -LiteralPath $workflow -Raw
$jobMatch = [regex]::Match(
    $workflowContent,
    '(?ms)^  network-isolated-build:\r?\n(?<job>.*?)(?=^  [a-zA-Z0-9_-]+:\r?$)')
if (-not $jobMatch.Success) {
    throw 'network-isolated build job is missing'
}
$job = $jobMatch.Groups['job'].Value
$runtimePatterns = @(
    '(?m)^          mkdir -p target/oci-context target/oci-empty-data\r?$',
    '(?m)^          docker build --network none --pull=false -f "\$PWD/Dockerfile\.runtime" -t geoserver-rs:ci target/oci-context ',
    '(?m)^          test "\$\(docker image inspect --format ''\{\{\.Config\.User\}\}'' geoserver-rs:ci\)" = ''10001:10001''\r?$',
    '(?m)^          runtime=\$\(docker run -d --network none --read-only --tmpfs /tmp:rw,nosuid,nodev,size=64m --cap-drop ALL --security-opt no-new-privileges -v "\$PWD/target/oci-empty-data:/data:ro" -e GEOSERVER_DATA_DIR=/data geoserver-rs:ci\)\r?$',
    '(?m)^          docker exec "\$runtime" /usr/local/bin/geoserver-rs --health-check\r?$',
    '(?m)^          docker stop --time 10 "\$runtime" > /dev/null\r?$',
    '(?m)^          test "\$\(docker inspect --format ''\{\{\.State\.ExitCode\}\}'' "\$runtime"\)" = ''0''\r?$',
    '(?m)^          docker image save --output target/oci-context/geoserver-rs-runtime\.tar geoserver-rs:ci\r?$',
    '(?m)^          test -s target/oci-context/geoserver-rs-runtime\.tar\r?$',
    '(?m)^          echo ''network_disabled=true'' >> "\$GITHUB_OUTPUT"\r?$'
)
foreach ($pattern in $runtimePatterns) {
    if ($job -notmatch $pattern) {
        throw 'hosted runtime rehearsal policy drift detected'
    }
}
if (@([regex]::Matches($job, '(?m)^          runtime=\$\(docker run ')).Count -ne 1) {
    throw 'hosted runtime container cardinality changed'
}
Write-Output 'CONTAINER_RUNTIME_REHEARSAL_POLICY_GATE=PASS'
Write-Output 'CONTAINER_SOURCE_POLICY_GATE=PASS'

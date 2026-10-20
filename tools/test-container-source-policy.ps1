$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$dockerfile = Join-Path $rust 'Dockerfile'
$runtimeDockerfile = Join-Path $rust 'Dockerfile.runtime'
$localRuntimeGate = Join-Path $rust 'tools\test-local-oci-runtime.ps1'
$localProductionMountGate = Join-Path $rust 'tools\test-local-oci-production-mounts.ps1'
$productionMountProbe = Join-Path $rust 'tools\hosted-production-mount-probe.sh'
$localRollbackGate = Join-Path $rust 'tools\test-local-oci-image-state-rollback.ps1'
$localRolloutGate = Join-Path $rust 'tools\test-shadow-canary-rollback.ps1'
$expected = @(
    'FROM rust:1.99.1-bookworm@sha256:e12566d5abc17a0da741628782cdb504b68b8961f5bfcf677936bf3e8b32de29 AS builder',
    'FROM debian:bookworm-slim@sha256:abd67ffcfa541b485a3dff59865ab629aa048a6c613e639d36e7456b0b229241 AS runtime'
)

if (-not (Test-Path -LiteralPath $dockerfile -PathType Leaf)) {
    throw 'Dockerfile is missing'
}
if (-not (Test-Path -LiteralPath $runtimeDockerfile -PathType Leaf)) {
    throw 'runtime-only Dockerfile is missing'
}
if (-not (Test-Path -LiteralPath $localRuntimeGate -PathType Leaf)) {
    throw 'local OCI runtime gate is missing'
}
if (-not (Test-Path -LiteralPath $localProductionMountGate -PathType Leaf) -or
    -not (Test-Path -LiteralPath $productionMountProbe -PathType Leaf) -or
    -not (Test-Path -LiteralPath $localRollbackGate -PathType Leaf)) {
    throw 'production-mount OCI gate is missing'
}
if (-not (Test-Path -LiteralPath $localRolloutGate -PathType Leaf)) {
    throw 'local shadow/canary rollback gate is missing'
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
$actionsGuard = & (Join-Path $PSScriptRoot 'test-github-actions-disabled.ps1') 2>&1 | Out-String
if ($actionsGuard -notmatch 'GITHUB_ACTIONS_DISABLED_POLICY_GATE=PASS') {
    throw 'container verification must not depend on GitHub Actions'
}
Write-Output 'CONTAINER_MANUAL_RUNTIME_POLICY_GATE=PASS'
$localGate = Get-Content -LiteralPath $localRuntimeGate -Raw
$localPatterns = @(
    "\`$builderImage = 'rust@sha256:af306cfa71d987911a781c37b59d7d67d934f49684058f96cf72079c3626bfe0'",
    "\`$runtimeImage = 'debian@sha256:abd67ffcfa541b485a3dff59865ab629aa048a6c613e639d36e7456b0b229241'",
    "'--network', 'none',\r?\n\s*'--read-only'",
    "'--cap-drop', 'ALL'",
    "'--security-opt', 'no-new-privileges'",
    "release_eligible = \`$false",
    "schema_version = 2",
    "profile = 'local-exact-commit'",
    "source_revision = \`$head",
    "candidate_image_digest = \`$imageId",
    "runtime_archive_digest = 'sha256:' \+",
    '(?m)^\s*& cargo vendor --manifest-path \(Join-Path \$rust ''Cargo\.toml''\) `\r?\n\s*--locked --versioned-dirs \$vendor \*> \$null\r?$',
    "& docker build --network none --pull=false -f .* \`$context \*> \`$null",
    "if \(\`$cleanupFailed -and \`$gatePassed\) \{ throw 'owned OCI container cleanup failed' \}",
    "if \(\`$gatePassed\) \{\r?\n\s*Write-Output 'LOCAL_OCI_RUNTIME_GATE=PASS'"
)
foreach ($pattern in $localPatterns) {
    if ($localGate -notmatch $pattern) {
        throw 'local OCI runtime gate policy drift detected'
    }
}
Write-Output 'LOCAL_OCI_RUNTIME_POLICY_GATE=PASS'
$productionGate = Get-Content -LiteralPath $localProductionMountGate -Raw
$productionProbe = Get-Content -LiteralPath $productionMountProbe -Raw
$productionPatterns = @(
    "'--network', 'none',\r?\n\s*'--read-only',\r?\n\s*'--init'",
    "'--cpus', '1'",
    "'--memory', '512m'",
    "'--pids-limit', '256'",
    'target=/data,readonly',
    'target=/cache',
    'target=/state',
    "release_eligible = \`$false",
    "if \(\`$beforeRestart -cne \`$afterRestart\)",
    'wmts_tile_cache_materialized = \$true',
    'wmts_tile_restart_stable = \$true',
    "Where-Object Name -cne '\.mutation\.lock'",
    "Write-Output 'LOCAL_OCI_PRODUCTION_MOUNTS_GATE=PASS'"
)
foreach ($pattern in $productionPatterns) {
    if ($productionGate -notmatch $pattern) {
        throw 'local production-mount OCI policy drift detected'
    }
}
if ($productionProbe -notmatch ': "\$\{TASTEGEO_PROBE_ADMIN_TOKEN:\?administrator probe credential is required\}"' -or
    $productionProbe -notmatch "request workspace_create POST '/rest/workspaces\.json' 201" -or
    $productionProbe -notmatch "request coverage_store_create POST '/rest/workspaces/oci_mount_probe/coveragestores\.json' 201" -or
    $productionProbe -notmatch "request coverage_create POST '/rest/workspaces/oci_mount_probe/coveragestores/oci_raster/coverages\.json' 201" -or
    $productionProbe -notmatch "request style_create POST '/rest/workspaces/oci_mount_probe/styles\?name=oci_raster' 201" -or
    $productionProbe -notmatch "request layer_style PUT '/rest/workspaces/oci_mount_probe/layers/oci_raster\.json' 200" -or
    $productionProbe -notmatch "request workspace_read GET '/rest/workspaces/oci_mount_probe\.json' 200" -or
    $productionProbe -notmatch 'PRODUCTION_MOUNT_TILE_SHA256=%s' -or
    $productionProbe -notmatch 'PRODUCTION_MOUNT_PROBE_TILE=PASS') {
    throw 'production-mount HTTP probe policy drift detected'
}
Write-Output 'LOCAL_OCI_PRODUCTION_MOUNTS_POLICY_GATE=PASS'
$rollbackGate = Get-Content -LiteralPath $localRollbackGate -Raw
$rollbackPatterns = @(
    'rollback requires two distinct immutable image identities',
    "profile = 'local-current-worktree-image-state-rollback'",
    'release_eligible = \$false',
    'automatic_rollback = \$false',
    'distinct_immutable_images = \$true',
    'matched_state_restored = \$true',
    'matched_cache_restored = \$true',
    'source_data_unchanged = \$true',
    "Write-Output 'LOCAL_OCI_IMAGE_STATE_ROLLBACK_GATE=PASS'",
    "Write-Output 'LOCAL_OCI_IMAGE_STATE_ROLLBACK_AUTOMATIC=false'",
    "Write-Output 'LOCAL_OCI_IMAGE_STATE_ROLLBACK_RELEASE_EVIDENCE=false'"
)
foreach ($pattern in $rollbackPatterns) {
    if ($rollbackGate -notmatch $pattern) {
        throw 'local image/state rollback OCI policy drift detected'
    }
}
Write-Output 'LOCAL_OCI_IMAGE_STATE_ROLLBACK_POLICY_GATE=PASS'
$rolloutGate = Get-Content -LiteralPath $localRolloutGate -Raw
$rolloutPatterns = @(
    "profile = 'local-shadow-canary-rollback'",
    'release_evidence = \$false',
    "'SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0'",
    "'SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0'",
    "'SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0'",
    "'SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.1'",
    "stage = 'shadow'",
    "stage = 'canary'",
    "action -cne 'advance'",
    "action -cne 'rollback'",
    'active_target = ''stable''',
    'post_rollback_safe_reads_equal = \$true',
    "Write-Output 'LOCAL_SHADOW_CANARY_ROLLBACK_GATE=PASS'",
    "Write-Output 'LOCAL_SHADOW_CANARY_ROLLBACK_RELEASE_EVIDENCE=false'",
    '\$global:LASTEXITCODE = 0'
)
foreach ($pattern in $rolloutPatterns) {
    if ($rolloutGate -notmatch $pattern) {
        throw 'local shadow/canary rollback policy drift detected'
    }
}
Write-Output 'LOCAL_SHADOW_CANARY_ROLLBACK_POLICY_GATE=PASS'
$runbookClosure = @(& (Join-Path $PSScriptRoot 'test-release-runbook-source-closure.ps1'))
if (@($runbookClosure | Where-Object {
            $_ -ceq 'RELEASE_RUNBOOK_SOURCE_CLOSURE_GATE=PASS'
        }).Count -ne 1) {
    throw 'release runbook source closure policy failed'
}
Write-Output 'RELEASE_RUNBOOK_SOURCE_CLOSURE_POLICY_GATE=PASS'
Write-Output 'CONTAINER_SOURCE_POLICY_GATE=PASS'

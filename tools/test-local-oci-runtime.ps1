param(
    [string]$OutputDirectory = '',
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidateRange(10, 120)][int]$HealthTimeoutSeconds = 45
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $rust ("target\local-oci-runtime-{0}" -f $PID)
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$targetRoot = [IO.Path]::GetFullPath((Join-Path $rust 'target'))
if (-not $output.StartsWith($targetRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'local OCI output must be a new directory below target'
}
if (Test-Path -LiteralPath $output) {
    throw 'local OCI output already exists'
}
if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
    throw 'Docker CLI is unavailable'
}
& docker info *> $null
if ($LASTEXITCODE -ne 0) { throw 'Docker engine is unavailable' }
$head = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $rust status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ([string]::IsNullOrWhiteSpace($ExpectedSourceCommit) -or $LASTEXITCODE -ne 0 -or
    $head -cne $ExpectedSourceCommit -or -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'local OCI runtime requires the exact clean source revision'
}

$builderImage = 'rust@sha256:af306cfa71d987911a781c37b59d7d67d934f49684058f96cf72079c3626bfe0'
$runtimeImage = 'debian@sha256:abd67ffcfa541b485a3dff59865ab629aa048a6c613e639d36e7456b0b229241'
$tag = "tastegeo-local-runtime:$PID"
$vendor = Join-Path $output 'vendor'
$buildTarget = Join-Path $output 'build-target'
$context = Join-Path $output 'context'
$emptyData = Join-Path $output 'empty-data'
$runtime = ''
$helper = ''
$gatePassed = $false

New-Item -ItemType Directory -Path $vendor, $buildTarget, $context, $emptyData | Out-Null
try {
    & cargo vendor --manifest-path (Join-Path $rust 'Cargo.toml') `
        --locked --versioned-dirs $vendor *> $null
    if ($LASTEXITCODE -ne 0) { throw 'locked dependency vendoring failed' }
    & docker pull $builderImage *> $null
    if ($LASTEXITCODE -ne 0) { throw 'pinned builder image pull failed' }
    & docker pull $runtimeImage *> $null
    if ($LASTEXITCODE -ne 0) { throw 'pinned runtime image pull failed' }

    $relativeVendor = [IO.Path]::GetRelativePath($rust, $vendor).Replace('\', '/')
    $buildScript = @"
printf '[source.crates-io]\nreplace-with = "vendored-sources"\n[source.vendored-sources]\ndirectory = "/workspace/$relativeVendor"\n' > /cargo-home/config.toml
bash /workspace/tools/hosted-build-trace.sh prepare /build-target/build-trace
source /build-target/build-trace/env.sh
cargo build --workspace --all-features --release --locked --offline
bash /workspace/tools/hosted-build-trace.sh summarize /build-target/build-trace /build-target /build-target/build-trace-summary.json
"@
    $buildArguments = @(
        'run', '--rm',
        '--network', 'none',
        '--read-only',
        '--tmpfs', '/cargo-home:rw,nosuid,nodev,size=32m',
        '--tmpfs', '/tmp:rw,nosuid,nodev,size=256m',
        '-e', 'CARGO_HOME=/cargo-home',
        '-e', 'CARGO_TARGET_DIR=/build-target',
        '-e', 'RUSTUP_TOOLCHAIN=1.99.0',
        '--mount', "type=bind,source=$rust,target=/workspace,readonly",
        '--mount', "type=bind,source=$buildTarget,target=/build-target",
        '-w', '/workspace',
        $builderImage,
        'bash', '-euc', $buildScript
    )
    & docker @buildArguments
    if ($LASTEXITCODE -ne 0) { throw 'network-isolated locked release build failed' }

    $helper = (& docker create $builderImage).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($helper)) {
        throw 'builder helper creation failed'
    }
    & docker cp "${helper}:/etc/ssl/certs/ca-certificates.crt" (Join-Path $context 'ca-certificates.crt') *> $null
    if ($LASTEXITCODE -ne 0) { throw 'CA bundle extraction failed' }
    & docker rm $helper *> $null
    if ($LASTEXITCODE -ne 0) { throw 'builder helper cleanup failed' }
    $helper = ''

    Copy-Item -LiteralPath (Join-Path $buildTarget 'release\server') -Destination (Join-Path $context 'geoserver-rs')
    Copy-Item -LiteralPath (Join-Path $rust 'LICENSE.md') -Destination $context
    Copy-Item -LiteralPath (Join-Path $rust 'NOTICE.md') -Destination $context
    & docker build --network none --pull=false -f (Join-Path $rust 'Dockerfile.runtime') -t $tag $context *> $null
    if ($LASTEXITCODE -ne 0) { throw 'runtime-only OCI image build failed' }
    $user = (& docker image inspect --format '{{.Config.User}}' $tag).Trim()
    if ($LASTEXITCODE -ne 0 -or $user -cne '10001:10001') {
        throw 'runtime OCI image is not configured for the fixed non-root identity'
    }
    $imageId = (& docker image inspect --format '{{.Id}}' $tag).Trim()
    if ($LASTEXITCODE -ne 0 -or $imageId -notmatch '^sha256:[0-9a-f]{64}$') {
        throw 'runtime OCI image identity is invalid'
    }

    $runArguments = @(
        'run', '-d',
        '--network', 'none',
        '--read-only',
        '--tmpfs', '/tmp:rw,nosuid,nodev,size=64m',
        '--cap-drop', 'ALL',
        '--security-opt', 'no-new-privileges',
        '--mount', "type=bind,source=$emptyData,target=/data,readonly",
        '-e', 'GEOSERVER_DATA_DIR=/data',
        $tag
    )
    $runtime = (& docker @runArguments).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($runtime)) {
        throw 'restricted OCI runtime start failed'
    }
    $deadline = [DateTime]::UtcNow.AddSeconds($HealthTimeoutSeconds)
    $healthy = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        $status = (& docker inspect --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}missing{{end}}' $runtime).Trim()
        if ($LASTEXITCODE -ne 0) { throw 'runtime health inspection failed' }
        if ($status -ceq 'healthy') { $healthy = $true; break }
        if ($status -ceq 'unhealthy') { break }
        Start-Sleep -Seconds 1
    }
    if (-not $healthy) { throw 'restricted OCI runtime did not become healthy' }
    & docker exec $runtime /usr/local/bin/geoserver-rs --health-check *> $null
    if ($LASTEXITCODE -ne 0) { throw 'in-container health command failed' }
    & docker stop --time 10 $runtime *> $null
    if ($LASTEXITCODE -ne 0) { throw 'graceful OCI stop failed' }
    $exitCode = [int]((& docker inspect --format '{{.State.ExitCode}}' $runtime).Trim())
    if ($LASTEXITCODE -ne 0 -or $exitCode -ne 0) { throw 'OCI runtime did not exit cleanly after SIGTERM' }

    $archive = Join-Path $context 'tastegeo-runtime.tar'
    & docker image save --output $archive $tag
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $archive -PathType Leaf)) {
        throw 'runtime OCI archive creation failed'
    }
    $archiveDigest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    $evidence = [ordered]@{
        schema_version = 2
        profile = 'local-exact-commit'
        release_eligible = $false
        source_revision = $head
        candidate_image_digest = $imageId
        runtime_archive_digest = 'sha256:' + $archiveDigest
        network_isolated_build = $true
        runtime_non_root = $true
        runtime_read_only = $true
        runtime_network_disabled = $true
        capabilities_dropped = $true
        no_new_privileges = $true
        health_passed = $true
        graceful_sigterm_exit_code = $exitCode
    }
    $evidence | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $output 'evidence.json') -Encoding utf8NoBOM
    $gatePassed = $true
} finally {
    $cleanupFailed = $false
    if (-not [string]::IsNullOrWhiteSpace($runtime)) {
        & docker rm -f $runtime *> $null
        if ($LASTEXITCODE -ne 0) { $cleanupFailed = $true }
    }
    if (-not [string]::IsNullOrWhiteSpace($helper)) {
        & docker rm -f $helper *> $null
        if ($LASTEXITCODE -ne 0) { $cleanupFailed = $true }
    }
    if ($cleanupFailed -and $gatePassed) { throw 'owned OCI container cleanup failed' }
}
if ($gatePassed) {
    Write-Output 'LOCAL_OCI_RUNTIME_GATE=PASS'
    Write-Output 'LOCAL_OCI_RELEASE_EVIDENCE=false'
}

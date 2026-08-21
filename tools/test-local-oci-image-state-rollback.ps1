param(
    [Parameter(Mandatory)][ValidatePattern('^[a-z0-9][a-z0-9._/-]{0,127}:[a-z0-9][a-z0-9._-]{0,127}$')][string]$PreviousImageTag,
    [Parameter(Mandatory)][ValidatePattern('^[a-z0-9][a-z0-9._/-]{0,127}:[a-z0-9][a-z0-9._-]{0,127}$')][string]$CurrentImageTag,
    [string]$OutputDirectory = '',
    [ValidateRange(10, 120)][int]$HealthTimeoutSeconds = 45
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $rust ("target\local-oci-image-state-rollback-{0}" -f $PID)
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$targetRoot = [IO.Path]::GetFullPath((Join-Path $rust 'target'))
if (-not $output.StartsWith($targetRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'rollback output must be a new directory below target'
}
if (Test-Path -LiteralPath $output) { throw 'rollback output already exists' }
& docker info *> $null
if ($LASTEXITCODE -ne 0) { throw 'Docker engine is unavailable' }
$previousImageId = (& docker image inspect $PreviousImageTag --format '{{.Id}}').Trim()
if ($LASTEXITCODE -ne 0 -or $previousImageId -notmatch '^sha256:[0-9a-f]{64}$') {
    throw 'previous runtime image is unavailable'
}
$currentImageId = (& docker image inspect $CurrentImageTag --format '{{.Id}}').Trim()
if ($LASTEXITCODE -ne 0 -or $currentImageId -notmatch '^sha256:[0-9a-f]{64}$') {
    throw 'current runtime image is unavailable'
}
if ($previousImageId -ceq $currentImageId) { throw 'rollback requires two distinct immutable image identities' }

$data = Join-Path $output 'data'
$cache = Join-Path $output 'cache'
$state = Join-Path $output 'state'
New-Item -ItemType Directory -Path $data, $cache, $state | Out-Null
$fixture = Join-Path (Split-Path -Parent $rust) 'geoserver\geoserver\data\release\coverages\img_sample\usa.tif'
if (-not (Test-Path -LiteralPath $fixture -PathType Leaf)) { throw 'bounded GeoTIFF fixture is unavailable' }
$dataFixture = Join-Path $data 'oci-raster.tif'
Copy-Item -LiteralPath $fixture -Destination $dataFixture
$dataHash = (Get-FileHash -LiteralPath $dataFixture -Algorithm SHA256).Hash
$readerToken = 'reader-' + [Guid]::NewGuid().ToString('N')
$adminToken = 'admin-' + [Guid]::NewGuid().ToString('N')
$builderImage = 'rust@sha256:af306cfa71d987911a781c37b59d7d67d934f49684058f96cf72079c3626bfe0'
$runtime = ''
$gatePassed = $false

function Start-Runtime([string]$ImageTag) {
    $arguments = @(
        'run', '-d', '--network', 'none', '--read-only', '--init',
        '--tmpfs', '/tmp:rw,nosuid,nodev,size=64m', '--cap-drop', 'ALL',
        '--security-opt', 'no-new-privileges', '--cpus', '1', '--memory', '512m',
        '--pids-limit', '256', '--mount', "type=bind,source=$data,target=/data,readonly",
        '--mount', "type=bind,source=$cache,target=/cache",
        '--mount', "type=bind,source=$state,target=/state",
        '-e', 'GEOSERVER_DATA_DIR=/data', '-e', 'GEOSERVER_RS_STATE_PATH=/state/catalog.json',
        '-e', 'GEOSERVER_RS_TILE_CACHE_DIR=/cache',
        '-e', 'GEOSERVER_RS_TILE_CACHE_MAX_TILE_BYTES=4194304',
        '-e', 'GEOSERVER_RS_TILE_CACHE_MAX_TOTAL_BYTES=67108864',
        '-e', "GEOSERVER_RS_BEARER_TOKEN=$readerToken",
        '-e', "GEOSERVER_RS_ADMIN_BEARER_TOKEN=$adminToken", $ImageTag
    )
    $identifier = (& docker @arguments).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($identifier)) {
        throw 'rollback runtime start failed'
    }
    return $identifier
}

function Wait-Healthy([string]$Identifier) {
    $deadline = [DateTime]::UtcNow.AddSeconds($HealthTimeoutSeconds)
    while ([DateTime]::UtcNow -lt $deadline) {
        $status = (& docker inspect --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}missing{{end}}' $Identifier).Trim()
        if ($LASTEXITCODE -ne 0) { throw 'rollback runtime health inspection failed' }
        if ($status -ceq 'healthy') { return }
        if ($status -ceq 'unhealthy') { break }
        Start-Sleep -Seconds 1
    }
    throw 'rollback runtime did not become healthy'
}

function Assert-Restrictions([string]$Identifier) {
    $item = @(& docker inspect $Identifier | ConvertFrom-Json)[0]
    $mounts = @($item.Mounts)
    if (-not $item.HostConfig.ReadonlyRootfs -or $item.HostConfig.NetworkMode -cne 'none' -or
        @($item.HostConfig.CapDrop) -notcontains 'ALL' -or
        @($item.HostConfig.SecurityOpt) -notcontains 'no-new-privileges' -or
        -not $item.HostConfig.Init -or [int64]$item.HostConfig.Memory -le 0 -or
        [int64]$item.HostConfig.NanoCpus -le 0 -or [int64]$item.HostConfig.PidsLimit -ne 256 -or
        @($mounts | Where-Object { $_.Destination -ceq '/data' -and -not $_.RW }).Count -ne 1 -or
        @($mounts | Where-Object { $_.Destination -ceq '/cache' -and $_.RW }).Count -ne 1 -or
        @($mounts | Where-Object { $_.Destination -ceq '/state' -and $_.RW }).Count -ne 1) {
        throw 'rollback runtime restriction contract failed'
    }
}

function Invoke-Probe([string]$Identifier, [bool]$Mutate) {
    $arguments = @(
        'run', '--rm', '--network', "container:$Identifier", '--read-only',
        '--tmpfs', '/tmp:rw,nosuid,nodev,size=16m', '--user', '65532:65532',
        '--cap-drop', 'ALL', '--security-opt', 'no-new-privileges',
        '-e', "TASTEGEO_PROBE_ADMIN_TOKEN=$adminToken",
        '-e', ('TASTEGEO_PROBE_MUTATE=' + $Mutate.ToString().ToLowerInvariant()),
        '--mount', "type=bind,source=$rust,target=/workspace,readonly", $builderImage,
        'bash', '/workspace/tools/hosted-production-mount-probe.sh'
    )
    $probeOutput = @(& docker @arguments)
    $probeOutput | ForEach-Object { Write-Host $_ }
    if ($LASTEXITCODE -ne 0) { throw 'rollback HTTP probe failed' }
    $digest = @($probeOutput | Where-Object { $_ -cmatch '^PRODUCTION_MOUNT_TILE_SHA256=[0-9a-f]{64}$' })
    if ($digest.Count -ne 1) { throw 'rollback tile digest evidence is missing' }
    return $digest[0].Substring('PRODUCTION_MOUNT_TILE_SHA256='.Length)
}

function Stop-Runtime([string]$Identifier) {
    & docker stop --time 10 $Identifier *> $null
    if ($LASTEXITCODE -ne 0 -or [int]((& docker inspect --format '{{.State.ExitCode}}' $Identifier).Trim()) -ne 0) {
        throw 'rollback runtime did not stop cleanly'
    }
    & docker rm $Identifier *> $null
    if ($LASTEXITCODE -ne 0) { throw 'rollback runtime cleanup failed' }
    $script:runtime = ''
}

function Get-ContentBinding {
    $statePath = Join-Path $state 'catalog.json'
    if (-not (Test-Path -LiteralPath $statePath -PathType Leaf)) { throw 'rollback state is missing' }
    $cacheHashes = @(Get-ChildItem -LiteralPath $cache -Recurse -File |
        Where-Object Name -cne '.mutation.lock' |
        ForEach-Object { (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash } |
        Sort-Object)
    if ($cacheHashes.Count -lt 1) { throw 'rollback cache is missing' }
    return [pscustomobject]@{
        State = (Get-FileHash -LiteralPath $statePath -Algorithm SHA256).Hash
        Cache = ($cacheHashes -join "`n")
        CacheCount = $cacheHashes.Count
        Data = (Get-FileHash -LiteralPath $dataFixture -Algorithm SHA256).Hash
    }
}

try {
    $runtime = Start-Runtime $PreviousImageTag
    Wait-Healthy $runtime
    Assert-Restrictions $runtime
    $baselineTile = Invoke-Probe $runtime $true
    Stop-Runtime $runtime
    $baseline = Get-ContentBinding

    $runtime = Start-Runtime $CurrentImageTag
    Wait-Healthy $runtime
    Assert-Restrictions $runtime
    $currentTile = Invoke-Probe $runtime $false
    Stop-Runtime $runtime
    $afterCurrent = Get-ContentBinding

    $runtime = Start-Runtime $PreviousImageTag
    Wait-Healthy $runtime
    Assert-Restrictions $runtime
    $rollbackTile = Invoke-Probe $runtime $false
    Stop-Runtime $runtime
    $afterRollback = Get-ContentBinding

    if ($baselineTile -cne $currentTile -or $baselineTile -cne $rollbackTile -or
        $baseline.State -cne $afterCurrent.State -or $baseline.State -cne $afterRollback.State -or
        $baseline.Cache -cne $afterCurrent.Cache -or $baseline.Cache -cne $afterRollback.Cache -or
        $baseline.Data -cne $dataHash -or $baseline.Data -cne $afterCurrent.Data -or
        $baseline.Data -cne $afterRollback.Data) {
        throw 'previous/current/rollback content binding changed'
    }

    [ordered]@{
        schema_version = 1
        profile = 'local-current-worktree-image-state-rollback'
        release_eligible = $false
        automatic_rollback = $false
        runtime_instances = 3
        previous_image_id = $previousImageId
        current_image_id = $currentImageId
        distinct_immutable_images = $true
        matched_state_restored = $true
        matched_cache_restored = $true
        source_data_unchanged = $true
        tile_bytes_stable = $true
        cache_file_count = $afterRollback.CacheCount
        tile_sha256 = $rollbackTile
        state_sha256 = $afterRollback.State.ToLowerInvariant()
        restrictions_passed = $true
        graceful_sigterm_exit_code = 0
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $output 'evidence.json') -Encoding utf8NoBOM
    $gatePassed = $true
} finally {
    $readerToken = $null
    $adminToken = $null
    if (-not [string]::IsNullOrWhiteSpace($runtime)) {
        & docker rm -f $runtime *> $null
        if ($LASTEXITCODE -ne 0 -and $gatePassed) { throw 'owned rollback runtime cleanup failed' }
    }
}
if ($gatePassed) {
    Write-Output 'LOCAL_OCI_IMAGE_STATE_ROLLBACK_GATE=PASS'
    Write-Output 'LOCAL_OCI_IMAGE_STATE_ROLLBACK_AUTOMATIC=false'
    Write-Output 'LOCAL_OCI_IMAGE_STATE_ROLLBACK_RELEASE_EVIDENCE=false'
}

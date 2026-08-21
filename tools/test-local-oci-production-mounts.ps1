param(
    [Parameter(Mandatory)][ValidatePattern('^[a-z0-9][a-z0-9._/-]{0,127}:[a-z0-9][a-z0-9._-]{0,127}$')][string]$ImageTag,
    [string]$OutputDirectory = '',
    [ValidateRange(10, 120)][int]$HealthTimeoutSeconds = 45
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $rust ("target\local-oci-production-mounts-{0}" -f $PID)
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$targetRoot = [IO.Path]::GetFullPath((Join-Path $rust 'target'))
if (-not $output.StartsWith($targetRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'production-mount output must be a new directory below target'
}
if (Test-Path -LiteralPath $output) { throw 'production-mount output already exists' }
& docker info *> $null
if ($LASTEXITCODE -ne 0) { throw 'Docker engine is unavailable' }
& docker image inspect $ImageTag *> $null
if ($LASTEXITCODE -ne 0) { throw 'runtime image is unavailable' }

$data = Join-Path $output 'data'
$cache = Join-Path $output 'cache'
$state = Join-Path $output 'state'
New-Item -ItemType Directory -Path $data, $cache, $state | Out-Null
$fixture = Join-Path (Split-Path -Parent $rust) 'geoserver\geoserver\data\release\coverages\img_sample\usa.tif'
if (-not (Test-Path -LiteralPath $fixture -PathType Leaf)) { throw 'bounded GeoTIFF fixture is unavailable' }
$fixtureBytes = [IO.File]::ReadAllBytes($fixture)
if ($fixtureBytes.Length -lt 8 -or
    -not (($fixtureBytes[0] -eq 0x49 -and $fixtureBytes[1] -eq 0x49 -and $fixtureBytes[2] -eq 0x2A -and $fixtureBytes[3] -eq 0x00) -or
          ($fixtureBytes[0] -eq 0x4D -and $fixtureBytes[1] -eq 0x4D -and $fixtureBytes[2] -eq 0x00 -and $fixtureBytes[3] -eq 0x2A))) {
    throw 'bounded raster fixture is not a TIFF document'
}
$dataFixture = Join-Path $data 'oci-raster.tif'
[IO.File]::WriteAllBytes($dataFixture, $fixtureBytes)
$fixtureBytes = $null
$dataFixtureHash = (Get-FileHash -LiteralPath $dataFixture -Algorithm SHA256).Hash
$readerToken = 'reader-' + [Guid]::NewGuid().ToString('N')
$adminToken = 'admin-' + [Guid]::NewGuid().ToString('N')
$builderImage = 'rust@sha256:af306cfa71d987911a781c37b59d7d67d934f49684058f96cf72079c3626bfe0'
$runtime = ''
$gatePassed = $false

function Start-ProductionRuntime {
    $arguments = @(
        'run', '-d',
        '--network', 'none',
        '--read-only',
        '--init',
        '--tmpfs', '/tmp:rw,nosuid,nodev,size=64m',
        '--cap-drop', 'ALL',
        '--security-opt', 'no-new-privileges',
        '--cpus', '1',
        '--memory', '512m',
        '--pids-limit', '256',
        '--mount', "type=bind,source=$data,target=/data,readonly",
        '--mount', "type=bind,source=$cache,target=/cache",
        '--mount', "type=bind,source=$state,target=/state",
        '-e', 'GEOSERVER_DATA_DIR=/data',
        '-e', 'GEOSERVER_RS_STATE_PATH=/state/catalog.json',
        '-e', 'GEOSERVER_RS_TILE_CACHE_DIR=/cache',
        '-e', 'GEOSERVER_RS_TILE_CACHE_MAX_TILE_BYTES=4194304',
        '-e', 'GEOSERVER_RS_TILE_CACHE_MAX_TOTAL_BYTES=67108864',
        '-e', "GEOSERVER_RS_BEARER_TOKEN=$readerToken",
        '-e', "GEOSERVER_RS_ADMIN_BEARER_TOKEN=$adminToken",
        $ImageTag
    )
    $identifier = (& docker @arguments).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($identifier)) {
        throw 'production-mount runtime start failed'
    }
    return $identifier
}

function Wait-Healthy([string]$Identifier) {
    $deadline = [DateTime]::UtcNow.AddSeconds($HealthTimeoutSeconds)
    while ([DateTime]::UtcNow -lt $deadline) {
        $status = (& docker inspect --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}missing{{end}}' $Identifier).Trim()
        if ($LASTEXITCODE -ne 0) { throw 'runtime health inspection failed' }
        if ($status -ceq 'healthy') { return }
        if ($status -ceq 'unhealthy') { break }
        Start-Sleep -Seconds 1
    }
    throw 'production-mount runtime did not become healthy'
}

function Assert-RuntimeRestrictions([string]$Identifier) {
    $inspection = @(& docker inspect $Identifier | ConvertFrom-Json)
    if ($LASTEXITCODE -ne 0 -or $inspection.Count -ne 1) { throw 'runtime inspection failed' }
    $container = $inspection[0]
    $mounts = @($container.Mounts)
    $dataMount = @($mounts | Where-Object Destination -ceq '/data')
    $cacheMount = @($mounts | Where-Object Destination -ceq '/cache')
    $stateMount = @($mounts | Where-Object Destination -ceq '/state')
    if (-not $container.HostConfig.ReadonlyRootfs -or
        $container.HostConfig.NetworkMode -cne 'none' -or
        @($container.HostConfig.CapDrop) -notcontains 'ALL' -or
        @($container.HostConfig.SecurityOpt) -notcontains 'no-new-privileges' -or
        -not $container.HostConfig.Init -or
        [int64]$container.HostConfig.Memory -le 0 -or
        [int64]$container.HostConfig.NanoCpus -le 0 -or
        [int64]$container.HostConfig.PidsLimit -ne 256 -or
        $dataMount.Count -ne 1 -or $dataMount[0].RW -or
        $cacheMount.Count -ne 1 -or -not $cacheMount[0].RW -or
        $stateMount.Count -ne 1 -or -not $stateMount[0].RW) {
        throw 'production runtime restriction or mount contract failed'
    }
}

function Invoke-Probe([string]$Identifier, [bool]$Mutate) {
    $arguments = @(
        'run', '--rm',
        '--network', "container:$Identifier",
        '--read-only',
        '--tmpfs', '/tmp:rw,nosuid,nodev,size=16m',
        '--user', '65532:65532',
        '--cap-drop', 'ALL',
        '--security-opt', 'no-new-privileges',
        '-e', "TASTEGEO_PROBE_ADMIN_TOKEN=$adminToken",
        '-e', ('TASTEGEO_PROBE_MUTATE=' + $Mutate.ToString().ToLowerInvariant()),
        '--mount', "type=bind,source=$rust,target=/workspace,readonly",
        $builderImage,
        'bash', '/workspace/tools/hosted-production-mount-probe.sh'
    )
    $probeOutput = @(& docker @arguments)
    $probeOutput | ForEach-Object { Write-Host $_ }
    if ($LASTEXITCODE -ne 0) { throw 'production-mount HTTP probe failed' }
    $digestLine = @($probeOutput | Where-Object { $_ -cmatch '^PRODUCTION_MOUNT_TILE_SHA256=[0-9a-f]{64}$' })
    if ($digestLine.Count -ne 1) { throw 'production-mount tile digest evidence is missing' }
    return $digestLine[0].Substring('PRODUCTION_MOUNT_TILE_SHA256='.Length)
}

try {
    $runtime = Start-ProductionRuntime
    Wait-Healthy $runtime
    Assert-RuntimeRestrictions $runtime
    $firstTileHash = Invoke-Probe $runtime $true
    & docker stop --time 10 $runtime *> $null
    if ($LASTEXITCODE -ne 0) { throw 'first production runtime stop failed' }
    if ([int]((& docker inspect --format '{{.State.ExitCode}}' $runtime).Trim()) -ne 0) {
        throw 'first production runtime exit was nonzero'
    }
    & docker rm $runtime *> $null
    if ($LASTEXITCODE -ne 0) { throw 'first production runtime cleanup failed' }
    $runtime = ''
    $cachedFiles = @(Get-ChildItem -LiteralPath $cache -Recurse -File | Where-Object Name -cne '.mutation.lock')
    if ($cachedFiles.Count -lt 1) { throw 'WMTS request did not materialize a cache entry' }
    $cacheHashesBeforeRestart = @($cachedFiles | ForEach-Object { (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash } | Sort-Object)

    $statePath = Join-Path $state 'catalog.json'
    if (-not (Test-Path -LiteralPath $statePath -PathType Leaf)) {
        throw 'durable state was not materialized on the writable state mount'
    }
    $beforeRestart = (Get-FileHash -LiteralPath $statePath -Algorithm SHA256).Hash
    $runtime = Start-ProductionRuntime
    Wait-Healthy $runtime
    Assert-RuntimeRestrictions $runtime
    $secondTileHash = Invoke-Probe $runtime $false
    if ($firstTileHash -cne $secondTileHash) { throw 'restarted WMTS tile bytes changed' }
    & docker stop --time 10 $runtime *> $null
    if ($LASTEXITCODE -ne 0) { throw 'restarted production runtime stop failed' }
    if ([int]((& docker inspect --format '{{.State.ExitCode}}' $runtime).Trim()) -ne 0) {
        throw 'restarted production runtime exit was nonzero'
    }
    $cacheHashesAfterRestart = @(Get-ChildItem -LiteralPath $cache -Recurse -File | Where-Object Name -cne '.mutation.lock' | ForEach-Object { (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash } | Sort-Object)
    if (($cacheHashesBeforeRestart -join "`n") -cne ($cacheHashesAfterRestart -join "`n")) {
        throw 'restarted WMTS cache bytes changed'
    }
    $afterRestart = (Get-FileHash -LiteralPath $statePath -Algorithm SHA256).Hash
    if ($beforeRestart -cne $afterRestart) { throw 'read-only restart changed durable state bytes' }
    if (@(Get-ChildItem -LiteralPath $data -Force).Count -ne 1 -or
        (Get-FileHash -LiteralPath $dataFixture -Algorithm SHA256).Hash -cne $dataFixtureHash) {
        throw 'read-only data mount was modified'
    }

    $evidence = [ordered]@{
        schema_version = 1
        profile = 'local-current-worktree-production-mounts'
        release_eligible = $false
        runtime_instances = 2
        safe_read_requests = 10
        authorized_write_requests = 5
        authorized_state_read_requests = 2
        data_mount_read_only = $true
        cache_mount_writable = $true
        wmts_tile_cache_materialized = $true
        wmts_tile_restart_stable = $true
        wmts_tile_sha256 = $secondTileHash
        wmts_cache_file_count = $cacheHashesAfterRestart.Count
        state_mount_writable = $true
        state_restart_persisted = $true
        state_read_only_restart_stable = $true
        root_read_only = $true
        network_disabled = $true
        capabilities_dropped = $true
        no_new_privileges = $true
        init_enabled = $true
        cpu_memory_pid_limits = $true
        health_passed = $true
        graceful_sigterm_exit_code = 0
        state_sha256 = $afterRestart.ToLowerInvariant()
    }
    $evidence | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $output 'evidence.json') -Encoding utf8NoBOM
    $gatePassed = $true
} finally {
    $readerToken = $null
    $adminToken = $null
    if (-not [string]::IsNullOrWhiteSpace($runtime)) {
        & docker rm -f $runtime *> $null
        if ($LASTEXITCODE -ne 0 -and $gatePassed) { throw 'owned production runtime cleanup failed' }
    }
}
if ($gatePassed) {
    Write-Output 'LOCAL_OCI_PRODUCTION_MOUNTS_GATE=PASS'
    Write-Output 'LOCAL_OCI_PRODUCTION_MOUNTS_RELEASE_EVIDENCE=false'
}

[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateRange(1, 99)] [int]$AttemptNumber,
    [switch]$Apply,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$attempt = [IO.Path]::GetFullPath(
    (Join-Path $repositoryRoot ".runtime\wfs20-cite-attempt-$AttemptNumber")
)
$fixture = Join-Path $attempt 'fixture'
$runtime = Join-Path $attempt 'official-wfs20'
$project = "tastegeo-wfs20-attempt$AttemptNumber"
$container = "${project}-postgres-1"
$volume = "${project}_pg_data"
$safePortStart = 20000
$safePortEnd = 39999

function New-PortReservations([int]$Count) {
    $reservations = [Collections.Generic.List[Net.Sockets.TcpListener]]::new()
    $selected = [Collections.Generic.HashSet[int]]::new()
    try {
        $seed = [BitConverter]::ToUInt32(
            [Security.Cryptography.RandomNumberGenerator]::GetBytes(4), 0
        )
        $span = $safePortEnd - $safePortStart + 1
        for ($offset = 0; $offset -lt $span -and $reservations.Count -lt $Count; $offset++) {
            $candidate = $safePortStart + [int](($seed + [uint32]$offset) % [uint32]$span)
            if (-not $selected.Add($candidate)) { continue }
            $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, $candidate)
            try {
                $listener.Start()
                $reservations.Add($listener)
            } catch {
                $listener.Stop()
            }
        }
        if ($reservations.Count -ne $Count) {
            throw 'safe loopback port reservations are unavailable'
        }
        $reservations
    } catch {
        foreach ($listener in $reservations) { $listener.Stop() }
        throw
    }
}

function Test-PublishedBinding([object]$Inspection, [int]$Port) {
    $bindings = @($Inspection.NetworkSettings.Ports.'5432/tcp')
    $bindings.Count -eq 1 -and
        [string]$bindings[0].HostIp -ceq '127.0.0.1' -and
        [string]$bindings[0].HostPort -ceq [string]$Port
}

function Test-TcpReady([int]$Port) {
    $client = [Net.Sockets.TcpClient]::new()
    try {
        $task = $client.ConnectAsync([Net.IPAddress]::Loopback, $Port)
        $task.Wait(1000) -and $client.Connected
    } catch {
        $false
    } finally {
        $client.Dispose()
    }
}

function Test-InitializationComplete([string]$LogText) {
    $LogText.Contains(
        'PostgreSQL init process complete; ready for start up.',
        [StringComparison]::Ordinal
    )
}

function Write-NewUtf8([string]$Path, [string]$Text) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($Text)
    try {
        $stream = [IO.File]::Open(
            $Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None
        )
        try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
        finally { $stream.Dispose() }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

$override = Join-Path $PSScriptRoot 'wfs20-cite-isolated\compose.attempt.override.yml'
$overrideText = Get-Content -LiteralPath $override -Raw -Encoding UTF8
foreach ($binding in @(
        '127.0.0.1:${TASTEGEO_WFS20_GEOSERVER_PORT',
        '127.0.0.1:${TASTEGEO_WFS20_TEAMENGINE_PORT',
        '127.0.0.1:${TASTEGEO_WFS20_POSTGIS_PORT',
        '${TASTEGEO_WFS10_PROFILE_SCRIPT:?WFS 1.0 profile SQL is required}'
    )) {
    if (-not $overrideText.Contains($binding, [StringComparison]::Ordinal)) {
        throw 'attempt Compose loopback binding contract is incomplete'
    }
}

if ($SelfTest) {
    $sample = [pscustomobject]@{
        NetworkSettings = [pscustomobject]@{
            Ports = [pscustomobject]@{
                '5432/tcp' = @([pscustomobject]@{
                        HostIp = '127.0.0.1'; HostPort = '23456'
                    })
            }
        }
    }
    if (-not (Test-PublishedBinding $sample 23456)) {
        throw 'published binding acceptance self-test failed'
    }
    $sample.NetworkSettings.Ports.'5432/tcp' = @()
    if (Test-PublishedBinding $sample 23456) {
        throw 'missing runtime binding was accepted'
    }
    if (-not (Test-InitializationComplete `
            "PostgreSQL init process complete; ready for start up.`n")) {
        throw 'initialization-complete marker was not accepted'
    }
    if (Test-InitializationComplete 'database system is ready to accept connections') {
        throw 'temporary database readiness was accepted as initialization completion'
    }
    [pscustomobject]@{
        schema_version = 1
        safe_port_start = $safePortStart
        safe_port_end = $safePortEnd
        explicit_loopback_compose = 'PASS'
        runtime_binding_rejection = 'PASS'
        temporary_database_rejection = 'PASS'
        final_initialization_marker = 'PASS'
        docker_started = $false
    } | ConvertTo-Json
    exit 0
}
if (-not $Apply) { throw 'Use -SelfTest or explicitly authorize fixture startup with -Apply' }

foreach ($directory in @($attempt, $fixture, $runtime)) {
    $item = Get-Item -LiteralPath $directory -Force
    if (-not $item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'attempt fixture directory boundary is invalid'
    }
}
$requiredRuntimeDirectories = @('data_dir', 'cache', 'history', 'logs', 'results', 'state')
$missingRuntimeDirectories = @($requiredRuntimeDirectories | Where-Object {
        -not (Test-Path -LiteralPath (Join-Path $runtime $_) -PathType Container)
    })
if ($missingRuntimeDirectories.Count -ne 0) {
    throw ('attempt runtime directory is incomplete: missing ' +
        ($missingRuntimeDirectories -join ', '))
}
$preparationPath = Join-Path $attempt 'runtime-preparation-state.json'
if (-not (Test-Path -LiteralPath $preparationPath -PathType Leaf)) {
    throw 'attempt runtime preparation state is missing'
}
$preparation = Get-Content -LiteralPath $preparationPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ([int]$preparation.schema_version -ne 1 -or
    [int]$preparation.attempt -ne $AttemptNumber -or
    -not [bool]$preparation.history_zero_state -or
    [bool]$preparation.fixture_started) {
    throw 'attempt runtime preparation state is invalid'
}
$historyPath = Join-Path $runtime 'history/feature-history.json'
if (-not (Test-Path -LiteralPath $historyPath -PathType Leaf)) {
    throw 'attempt runtime history is missing'
}
$historyState = Get-Content -LiteralPath $historyPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ([int]$historyState.schema_version -ne 1 -or @($historyState.chains).Count -ne 0) {
    throw 'attempt runtime history is not zero-state'
}
if (@(docker ps -a --format '{{.Names}}' | Where-Object { $_ -ceq $container }).Count) {
    throw 'attempt container already exists'
}
if (@(docker volume ls --format '{{.Name}}' | Where-Object { $_ -ceq $volume }).Count) {
    throw 'attempt volume already exists'
}

$reservations = @(New-PortReservations 3)
$postgresPort = ([Net.IPEndPoint]$reservations[0].LocalEndpoint).Port
$geoserverPort = ([Net.IPEndPoint]$reservations[1].LocalEndpoint).Port
$teamenginePort = ([Net.IPEndPoint]$reservations[2].LocalEndpoint).Port
$password = [Convert]::ToBase64String(
    [Security.Cryptography.RandomNumberGenerator]::GetBytes(36)
).TrimEnd('=').Replace('+', 'A').Replace('/', 'B')
$templatePath = Join-Path $PSScriptRoot 'wfs20-cite-isolated\01-init-user.sh.template'
$initText = (Get-Content -LiteralPath $templatePath -Raw -Encoding UTF8).Replace(
    '${TASTEGEO_POSTGIS_PASSWORD}', $password, [StringComparison]::Ordinal
)
if ($initText.Contains('${TASTEGEO_POSTGIS_PASSWORD}', [StringComparison]::Ordinal) -or
    $initText.Contains('template_postgis', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'attempt initializer materialization is invalid'
}
$init = Join-Path $fixture '01-init-user.sh'
Write-NewUtf8 $init $initText

$encoded = [Uri]::EscapeDataString($password)
$data = Join-Path $runtime 'data_dir'
$cache = Join-Path $runtime 'cache'
$envPath = Join-Path $fixture 'wfs20-candidate.env'
$envText = @"
REFERENCE_URL=http://127.0.0.1:1/geoserver
GEOSERVER_DATA_DIR=$data
POSTGIS_URL=postgresql://cite:$encoded@127.0.0.1:$postgresPort/cite_wfs20?sslmode=disable
"@ -replace "`r", ''
Write-NewUtf8 $envPath $envText

$metadata = [ordered]@{
    schema_version = 3
    attempt = $AttemptNumber
    compose_project = $project
    postgres_container = $container
    database_name = 'cite_wfs20'
    postgres_port = $postgresPort
    geoserver_reserved_port = $geoserverPort
    teamengine_reserved_port = $teamenginePort
    port_selection_range = "$safePortStart-$safePortEnd"
    requested_host_ip = '127.0.0.1'
    fresh_project = $true
    fresh_volume = $true
    shared_postgis_used = $false
    shared_data_dir_used = $false
    runtime_port_binding_verified = $false
    host_tcp_verified = $false
    initialization_complete_verified = $false
    final_database_readiness_verified = $false
    final_readiness_consecutive_probes = 0
    wfs10_profile_table_count = 0
    wfs10_profile_inventory_verified = $false
}
Write-NewUtf8 (Join-Path $fixture 'runtime-metadata.json') `
    ((($metadata | ConvertTo-Json) -replace "`r", '') + "`n")
Write-NewUtf8 (Join-Path $fixture 'compose-up-invoked.marker') `
    ([DateTime]::UtcNow.ToString('O') + "`n")

$projectEnv = [IO.Path]::GetFullPath((Join-Path $repositoryRoot '.env'))
$sourceLine = Get-Content -LiteralPath $projectEnv | Where-Object {
    $_ -match '^GEOSERVER_SOURCE='
} | Select-Object -First 1
if (-not $sourceLine) { throw 'GEOSERVER_SOURCE is missing' }
$geoserverSource = $sourceLine.Substring($sourceLine.IndexOf('=') + 1).Trim().Trim('"').Trim("'")
$base = Join-Path $geoserverSource 'build\cite\compose.yml'
$wfs = Join-Path $geoserverSource 'build\cite\wfs20\compose.override.yml'
$applicabilitySql = Join-Path $PSScriptRoot 'wfs20-cite-isolated\03-full-applicability.sql'
$wfs10SourceSql = Join-Path $geoserverSource `
    'build\cite\wfs10\citewfs-1.0\cite_data_postgis2.sql'
$wfs10ProfileSql = Join-Path $fixture '04-wfs10-profile.sql'
& pwsh -NoProfile -File (Join-Path $PSScriptRoot `
    'materialize-wfs10-cite-postgis-profile.ps1') `
    -SourceSql $wfs10SourceSql `
    -DestinationSql $wfs10ProfileSql `
    -ExpectedSourceSha256 'd0bb39e8162b7f59fbda106c6c27d9be95712e0de97d314304763a750069b9f8' `
    -Apply
if ($LASTEXITCODE -ne 0) { throw 'WFS 1.0 PostGIS profile materialization failed' }

$env:TASTEGEO_WFS20_DATA_DIR = $data
$env:TASTEGEO_WFS20_LOG_DIR = Join-Path $runtime 'logs'
$env:TASTEGEO_WFS20_CACHE_DIR = $cache
$env:TASTEGEO_WFS20_RESULT_DIR = Join-Path $runtime 'results'
$env:TASTEGEO_WFS20_INIT_SCRIPT = $init
$env:TASTEGEO_WFS20_APPLICABILITY_SCRIPT = $applicabilitySql
$env:TASTEGEO_WFS10_PROFILE_SCRIPT = $wfs10ProfileSql
$env:TASTEGEO_WFS20_GEOSERVER_PORT = [string]$geoserverPort
$env:TASTEGEO_WFS20_TEAMENGINE_PORT = [string]$teamenginePort
$env:TASTEGEO_WFS20_POSTGIS_PORT = [string]$postgresPort
try {
    foreach ($reservation in $reservations) { $reservation.Stop() }
    $docker = (Get-Command docker -ErrorAction Stop).Source
    $process = Start-Process -FilePath $docker -ArgumentList @(
        'compose', '-p', $project, '-f', $base, '-f', $wfs, '-f', $override,
        'up', '-d', 'postgres'
    ) -RedirectStandardOutput (Join-Path $fixture 'compose-up.stdout.log') `
        -RedirectStandardError (Join-Path $fixture 'compose-up.stderr.log') `
        -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw 'attempt Compose startup failed' }
} finally {
    foreach ($reservation in $reservations) { $reservation.Stop() }
    foreach ($name in @(
            'TASTEGEO_WFS20_DATA_DIR', 'TASTEGEO_WFS20_LOG_DIR',
            'TASTEGEO_WFS20_CACHE_DIR', 'TASTEGEO_WFS20_RESULT_DIR',
            'TASTEGEO_WFS20_INIT_SCRIPT', 'TASTEGEO_WFS20_APPLICABILITY_SCRIPT',
            'TASTEGEO_WFS10_PROFILE_SCRIPT',
            'TASTEGEO_WFS20_GEOSERVER_PORT', 'TASTEGEO_WFS20_TEAMENGINE_PORT',
            'TASTEGEO_WFS20_POSTGIS_PORT'
        )) {
        Remove-Item "Env:$name" -ErrorAction SilentlyContinue
    }
    $password = $null
    $encoded = $null
    $initText = $null
    $envText = $null
}

$deadline = [DateTime]::UtcNow.AddSeconds(120)
$published = $false
$tcpReady = $false
$databaseReady = $false
$initializationComplete = $false
$consecutiveFinalReady = 0
while ([DateTime]::UtcNow -lt $deadline) {
    $inspectionText = docker inspect $container 2>$null
    if ($LASTEXITCODE -eq 0) {
        $inspection = ($inspectionText | ConvertFrom-Json -Depth 64)[0]
        $published = Test-PublishedBinding $inspection $postgresPort
        if ($published) { $tcpReady = Test-TcpReady $postgresPort }
        if ($published -and $tcpReady) {
            $containerLogs = (docker logs $container 2>&1 | Out-String)
            $initializationComplete = Test-InitializationComplete $containerLogs
            if ($initializationComplete) {
                docker exec $container pg_isready -U postgres -d cite_wfs20 *> $null
                $readyExit = $LASTEXITCODE
                docker exec $container psql -U postgres -d cite_wfs20 -Atqc 'SELECT 1' *> $null
                $queryExit = $LASTEXITCODE
                if ($readyExit -eq 0 -and $queryExit -eq 0) {
                    $consecutiveFinalReady++
                    if ($consecutiveFinalReady -ge 3) {
                        $databaseReady = $true
                        break
                    }
                } else {
                    $consecutiveFinalReady = 0
                }
            } else {
                $consecutiveFinalReady = 0
            }
        }
    }
    Start-Sleep -Milliseconds 500
}
$metadata.runtime_port_binding_verified = $published
$metadata.host_tcp_verified = $tcpReady
$metadata.database_readiness_verified = $databaseReady
$metadata.initialization_complete_verified = $initializationComplete
$metadata.final_database_readiness_verified = $databaseReady
$metadata.final_readiness_consecutive_probes = $consecutiveFinalReady
[IO.File]::WriteAllText(
    (Join-Path $fixture 'runtime-metadata.json'),
    ((($metadata | ConvertTo-Json) -replace "`r", '') + "`n"),
    [Text.UTF8Encoding]::new($false)
)
if (-not $published) { throw 'Docker runtime did not publish the attempt PostGIS port' }
if (-not $tcpReady) { throw 'attempt PostGIS host TCP endpoint is unavailable' }
if (-not $initializationComplete) { throw 'attempt PostGIS initialization did not complete' }
if (-not $databaseReady) { throw 'attempt PostGIS readiness timed out' }

$expectedWfs10Tables = @(
    'Deletes', 'Fifteen', 'Inserts', 'Lines', 'Locks', 'MLines', 'MPoints',
    'MPolygons', 'Nulls', 'Other', 'Points', 'Polygons', 'Seven', 'Updates'
) | Sort-Object
$tableList = $expectedWfs10Tables | ForEach-Object { "'$($_.Replace("'", "''"))'" }
$tableQuery = "SELECT table_name FROM information_schema.tables WHERE table_schema='public' " +
    "AND table_name IN ($($tableList -join ',')) ORDER BY table_name"
$actualWfs10Tables = @(& docker exec $container psql -U cite -d cite_wfs20 -Atqc $tableQuery)
if ($LASTEXITCODE -ne 0 -or
    ($actualWfs10Tables -join "`n") -cne ($expectedWfs10Tables -join "`n")) {
    throw 'attempt PostGIS WFS 1.0 profile inventory is incomplete'
}
$metadata.wfs10_profile_table_count = $actualWfs10Tables.Count
$metadata.wfs10_profile_inventory_verified = $true
[IO.File]::WriteAllText(
    (Join-Path $fixture 'runtime-metadata.json'),
    ((($metadata | ConvertTo-Json) -replace "`r", '') + "`n"),
    [Text.UTF8Encoding]::new($false)
)

$preparation.fixture_started = $true
[IO.File]::WriteAllText(
    $preparationPath,
    ((($preparation | ConvertTo-Json -Depth 4) -replace "`r", '') + "`n"),
    [Text.UTF8Encoding]::new($false)
)

Write-Output "ATTEMPT${AttemptNumber}_FIXTURE_START=PASS"
Write-Output "ATTEMPT${AttemptNumber}_RUNTIME_PORT_BINDING=PASS"
Write-Output "ATTEMPT${AttemptNumber}_HOST_TCP=PASS"
Write-Output "ATTEMPT${AttemptNumber}_FINAL_DATABASE_READINESS=PASS"
Write-Output "ATTEMPT${AttemptNumber}_WFS10_PROFILE_INVENTORY=PASS"

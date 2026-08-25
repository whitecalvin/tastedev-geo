param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [ValidatePattern('^[a-z][a-z0-9_-]{2,62}$')]
    [string]$ProjectName = 'tastegeo-wfs10-cite',
    [ValidateRange(5, 1024)] [int]$MinimumFreeDiskGiB = 10,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$requiredServices = @('geoserver', 'postgres', 'teamengine')
$reservedProjectNames = @('cite', 'default', 'geoserver', 'tastegeo')

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and
                (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

function Assert-SafeProjectName([string]$Name) {
    if ($Name -notmatch '^[a-z][a-z0-9_-]{2,62}$' -or
        $reservedProjectNames -ccontains $Name -or
        -not $Name.StartsWith('tastegeo-wfs10-', [StringComparison]::Ordinal)) {
        throw 'WFS 1.0 CITE Compose project name is not isolated'
    }
}

function Assert-ExactServiceSet([object]$Services) {
    $actual = @($Services.PSObject.Properties.Name | Sort-Object)
    $expected = @($requiredServices | Sort-Object)
    if ($actual.Count -ne $expected.Count -or
        @(Compare-Object $actual $expected -SyncWindow 0).Count -ne 0) {
        throw 'WFS 1.0 CITE Compose service set is invalid'
    }
    foreach ($name in $requiredServices) {
        $service = $Services.PSObject.Properties[$name].Value
        if ([string]::IsNullOrWhiteSpace([string]$service.image) -and $null -eq $service.build) {
            throw 'WFS 1.0 CITE Compose service has neither an image nor a build contract'
        }
    }
}

function Test-PortAvailable([int]$Port) {
    $active = [Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners()
    if (@($active | Where-Object { $_.Port -eq $Port }).Count -gt 0) {
        return $false
    }
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Any, $Port)
    $listener.ExclusiveAddressUse = $true
    try {
        $listener.Start()
        return $true
    } catch [Net.Sockets.SocketException] {
        return $false
    } finally {
        try { $listener.Stop() } catch { }
    }
}

function Get-BindSource([object]$Volume) {
    if ([string]$Volume.type -cne 'bind' -or [string]::IsNullOrWhiteSpace([string]$Volume.source)) {
        return $null
    }
    [IO.Path]::GetFullPath([string]$Volume.source)
}

function Test-PathWithin([string]$Candidate, [string]$Root) {
    $rootFull = [IO.Path]::GetFullPath($Root).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    $candidateFull = [IO.Path]::GetFullPath($Candidate)
    $candidateFull.StartsWith($rootFull, [StringComparison]::OrdinalIgnoreCase)
}

function Assert-LfShellScript([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or
        $item.Length -lt 4 -or $item.Length -gt 64KB) {
        throw 'WFS 1.0 CITE init script is not a bounded regular file'
    }
    $bytes = [IO.File]::ReadAllBytes($item.FullName)
    if ($bytes[0] -ne [byte][char]'#' -or $bytes[1] -ne [byte][char]'!' -or
        $bytes -contains 0 -or $bytes -contains 13 -or
        ($bytes.Length -ge 3 -and $bytes[0] -eq 239 -and $bytes[1] -eq 187 -and
        $bytes[2] -eq 191)) {
        throw 'WFS 1.0 CITE init script must be BOM-free LF shell text with a shebang'
    }
}

function Invoke-SelfTest {
    Assert-SafeProjectName 'tastegeo-wfs10-selftest'
    $projectRejected = $false
    try { Assert-SafeProjectName 'geoserver' } catch { $projectRejected = $true }
    if (-not $projectRejected) { throw 'Compose preflight accepted a reserved project name' }
    Write-Output 'WFS10_CITE_COMPOSE_PROJECT_ISOLATION_SELF_TEST=PASS'

    $services = [pscustomobject]@{
        geoserver = [pscustomobject]@{ image = 'fixture'; build = $null }
        postgres = [pscustomobject]@{ image = 'fixture'; build = $null }
        teamengine = [pscustomobject]@{ image = 'fixture'; build = $null }
    }
    Assert-ExactServiceSet $services
    $serviceRejected = $false
    try {
        Assert-ExactServiceSet ([pscustomobject]@{
                geoserver = $services.geoserver
                postgres = $services.postgres
            })
    } catch { $serviceRejected = $true }
    if (-not $serviceRejected) { throw 'Compose preflight accepted a truncated service set' }
    Write-Output 'WFS10_CITE_COMPOSE_SERVICE_SET_SELF_TEST=PASS'

    $probe = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $probe.ExclusiveAddressUse = $true
    $probe.Start()
    try {
        $port = ([Net.IPEndPoint]$probe.LocalEndpoint).Port
        if (Test-PortAvailable $port) { throw 'Compose preflight missed a bound port' }
    } finally { $probe.Stop() }
    if (-not (Test-PortAvailable $port)) { throw 'Compose preflight did not release its port probe' }
    Write-Output 'WFS10_CITE_COMPOSE_PORT_CONFLICT_SELF_TEST=PASS'

    $temporary = Join-Path ([IO.Path]::GetTempPath()) `
        ('tastegeo-wfs10-shell-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporary) | Out-Null
    try {
        $lf = Join-Path $temporary 'valid.sh'
        $crlf = Join-Path $temporary 'invalid.sh'
        [IO.File]::WriteAllBytes($lf, [Text.Encoding]::UTF8.GetBytes("#!/bin/sh`necho ok`n"))
        [IO.File]::WriteAllBytes($crlf, [Text.Encoding]::UTF8.GetBytes("#!/bin/sh`r`necho no`r`n"))
        Assert-LfShellScript $lf
        $crlfRejected = $false
        try { Assert-LfShellScript $crlf } catch { $crlfRejected = $true }
        if (-not $crlfRejected) { throw 'Compose preflight accepted a CRLF init script' }
    } finally {
        Remove-Item -LiteralPath $temporary -Recurse -Force
    }
    Write-Output 'WFS10_CITE_COMPOSE_LF_SCRIPT_SELF_TEST=PASS'
    Write-Output 'WFS10_CITE_COMPOSE_PREFLIGHT_SELF_TEST=PASS'
}

if ($SelfTest) {
    Invoke-SelfTest
    exit 0
}

Assert-SafeProjectName $ProjectName
if (-not (Test-Path -LiteralPath $EnvFile -PathType Leaf)) { throw 'environment file is missing' }
$source = Get-Setting 'GEOSERVER_SOURCE'
if ([string]::IsNullOrWhiteSpace($source)) { throw 'GEOSERVER_SOURCE is missing' }
$citeRoot = Join-Path $source 'build/cite'
$baseCompose = Join-Path $citeRoot 'compose.yml'
$overrideCompose = Join-Path $citeRoot 'wfs10/compose.override.yml'
$fixtureRoot = Join-Path $citeRoot 'wfs10/citewfs-1.0'
$sqlPath = Join-Path $fixtureRoot 'cite_data_postgis2.sql'
$initScriptPath = Join-Path $citeRoot 'wfs10/01-init-user.sh'
foreach ($path in @($baseCompose, $overrideCompose, $sqlPath, $initScriptPath)) {
    $item = Get-Item -LiteralPath $path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or $item.Length -gt 4MB) {
        throw 'WFS 1.0 CITE Compose input is not a bounded regular file'
    }
}
Assert-LfShellScript $initScriptPath

$sourceValidator = Join-Path $PSScriptRoot 'test-wfs10-cite-standard-fixture.ps1'
$sourceGate = (& pwsh -NoProfile -File $sourceValidator -EnvFile $EnvFile -SourceOnly 2>&1 | Out-String)
$sourceGateExit = $LASTEXITCODE
if ($sourceGateExit -ne 0 -or $sourceGate -notmatch 'WFS10_CITE_SOURCE_FIXTURE_GATE=PASS' -or
    $sourceGate -notmatch 'WFS10_CITE_SOURCE_SQL_DESTRUCTIVE=True') {
    throw 'WFS 1.0 CITE source fixture gate failed'
}

if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
    throw 'Docker CLI is unavailable'
}
& docker info --format '{{.ServerVersion}}' 2>$null | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Docker engine is unavailable' }
& docker compose version --short 2>$null | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Docker Compose is unavailable' }

Push-Location $citeRoot
try {
    $configText = (& docker compose -p $ProjectName -f $baseCompose -f $overrideCompose `
            config --format json 2>$null | Out-String)
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($configText) -or
        $configText.Length -gt 16MB) {
        throw 'WFS 1.0 CITE Compose configuration could not be bounded and resolved'
    }
} finally { Pop-Location }
try { $config = $configText | ConvertFrom-Json -Depth 32 } catch {
    throw 'WFS 1.0 CITE Compose configuration is not valid JSON'
}
if ([string]$config.name -cne $ProjectName) {
    throw 'WFS 1.0 CITE Compose project identity differs'
}
Assert-ExactServiceSet $config.services

$bindSources = [Collections.Generic.List[string]]::new()
$publishedPorts = [Collections.Generic.List[int]]::new()
foreach ($serviceName in $requiredServices) {
    $service = $config.services.PSObject.Properties[$serviceName].Value
    foreach ($volume in @($service.volumes)) {
        $bindSource = Get-BindSource $volume
        if ($null -ne $bindSource) {
            if (-not (Test-PathWithin -Candidate $bindSource -Root $citeRoot)) {
                throw 'WFS 1.0 CITE Compose bind mount escapes the pinned CITE source root'
            }
            $bindSources.Add($bindSource)
        }
    }
    foreach ($port in @($service.ports)) {
        if ($null -ne $port -and -not [string]::IsNullOrWhiteSpace([string]$port.published)) {
            $published = [int]$port.published
            if ($published -lt 1 -or $published -gt 65535) {
                throw 'WFS 1.0 CITE Compose published port is invalid'
            }
            $publishedPorts.Add($published)
        }
    }
}
if ($bindSources.Count -eq 0 -or $bindSources -cnotcontains [IO.Path]::GetFullPath($sqlPath)) {
    throw 'WFS 1.0 CITE Compose configuration does not bind the validated SQL fixture'
}
if (@($publishedPorts | Sort-Object -Unique).Count -ne $publishedPorts.Count) {
    throw 'WFS 1.0 CITE Compose configuration publishes duplicate ports'
}
$conflicts = @($publishedPorts | Where-Object { -not (Test-PortAvailable $_) })

$containerIds = @(& docker ps -a --filter "label=com.docker.compose.project=$ProjectName" `
    --format '{{.ID}}' 2>$null)
$networkIds = @(& docker network ls --filter "label=com.docker.compose.project=$ProjectName" `
    --format '{{.ID}}' 2>$null)
$volumeNames = @(& docker volume ls --filter "label=com.docker.compose.project=$ProjectName" `
    --format '{{.Name}}' 2>$null)
if ($containerIds.Count -gt 0 -or $networkIds.Count -gt 0 -or $volumeNames.Count -gt 0) {
    throw 'WFS 1.0 CITE Compose project is not zero-state'
}

$workspaceDrive = [IO.DriveInfo]::new([IO.Path]::GetPathRoot((Get-Location).Path))
$freeDiskGiB = [math]::Floor($workspaceDrive.AvailableFreeSpace / 1GB)
if ($freeDiskGiB -lt $MinimumFreeDiskGiB) {
    throw 'WFS 1.0 CITE Compose workspace disk headroom is insufficient'
}

Write-Output "WFS10_CITE_COMPOSE_SERVICE_COUNT=$($requiredServices.Count)"
Write-Output "WFS10_CITE_COMPOSE_BIND_SOURCE_COUNT=$($bindSources.Count)"
Write-Output "WFS10_CITE_COMPOSE_PUBLISHED_PORT_COUNT=$($publishedPorts.Count)"
Write-Output "WFS10_CITE_COMPOSE_PORT_CONFLICT_COUNT=$($conflicts.Count)"
Write-Output "WFS10_CITE_COMPOSE_EXISTING_CONTAINER_COUNT=$($containerIds.Count)"
Write-Output "WFS10_CITE_COMPOSE_EXISTING_NETWORK_COUNT=$($networkIds.Count)"
Write-Output "WFS10_CITE_COMPOSE_EXISTING_VOLUME_COUNT=$($volumeNames.Count)"
Write-Output "WFS10_CITE_COMPOSE_FREE_DISK_GIB=$freeDiskGiB"
if ($conflicts.Count -gt 0) {
    Write-Output 'WFS10_CITE_COMPOSE_PREFLIGHT_GATE=HOLD'
    exit 3
}
Write-Output 'WFS10_CITE_COMPOSE_PREFLIGHT_GATE=PASS'

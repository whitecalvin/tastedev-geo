$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$launcher = Join-Path $PSScriptRoot 'start-wfs20-cite-attempt-postgis.ps1'
$runner = Join-Path $PSScriptRoot 'run-ogc-cite-console.ps1'
$override = Join-Path $PSScriptRoot 'wfs20-cite-isolated\compose.attempt.override.yml'

$selfTestAttempt = 99
$result = & pwsh -NoProfile -File $launcher -AttemptNumber $selfTestAttempt -SelfTest |
    ConvertFrom-Json
if ([string]$result.explicit_loopback_compose -cne 'PASS' -or
    [string]$result.runtime_binding_rejection -cne 'PASS' -or
    [string]$result.temporary_database_rejection -cne 'PASS' -or
    [string]$result.final_initialization_marker -cne 'PASS' -or
    [bool]$result.docker_started) {
    throw 'host-port publication launcher self-test failed'
}
$text = Get-Content -LiteralPath $launcher -Raw -Encoding UTF8
foreach ($required in @(
        'safePortStart = 20000', 'safePortEnd = 39999',
        'Test-PublishedBinding', 'Test-TcpReady',
        "NetworkSettings.Ports.'5432/tcp'",
        'runtime-preparation-state.json',
        'history/feature-history.json',
        'attempt runtime history is not zero-state',
        'PostgreSQL init process complete; ready for start up.',
        'final_readiness_consecutive_probes',
        'Docker runtime did not publish the attempt PostGIS port'
    )) {
    if (-not $text.Contains($required, [StringComparison]::Ordinal)) {
        throw 'host-port fail-closed contract is incomplete'
    }
}
$compose = Get-Content -LiteralPath $override -Raw -Encoding UTF8
if (@([regex]::Matches($compose, '127\.0\.0\.1:\$\{TASTEGEO_WFS20_')).Count -ne 3) {
    throw 'attempt services are not all confined to loopback'
}
$runnerText = Get-Content -LiteralPath $runner -Raw -Encoding UTF8
foreach ($required in @(
        '$metadataVersion -notin @(1, 2, 3)',
        'runtime_port_binding_verified', 'host_tcp_verified',
        'database_readiness_verified', 'requested_host_ip',
        'initialization_complete_verified', 'final_database_readiness_verified',
        'final_readiness_consecutive_probes'
    )) {
    if (-not $runnerText.Contains($required, [StringComparison]::Ordinal)) {
        throw 'runner does not enforce version 2 publication metadata'
    }
}
if (Test-Path -LiteralPath (
        Join-Path $root ".runtime\wfs20-cite-attempt-$selfTestAttempt"
    )) {
    throw 'self-test created attempt state'
}

Write-Output 'WFS20_CITE_HOST_PORT_PUBLICATION_CONTRACT=PASS'
Write-Output 'WFS20_CITE_SELF_TEST_ATTEMPT_CREATED=FALSE'

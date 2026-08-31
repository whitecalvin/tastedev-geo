param(
    [string]$EnvFile,
    [ValidatePattern('^[a-z][a-z0-9_-]{2,62}$')]
    [string]$ProjectName = 'tastegeo-wfs10-cite',
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$normalEnvFile = [IO.Path]::GetFullPath((Join-Path $projectRoot '..\.env'))

function Get-FileSetting([string]$Path, [string]$Name) {
    foreach ($line in Get-Content -LiteralPath $Path -Encoding UTF8) {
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

function Assert-DistinctTaskEnvironment([string]$TaskPath, [string]$NormalPath) {
    if ([string]::IsNullOrWhiteSpace($TaskPath) -or
        [IO.Path]::GetFullPath($TaskPath) -ceq [IO.Path]::GetFullPath($NormalPath)) {
        throw 'an isolated task-local environment file is required'
    }
}

function Assert-DistinctIdentities([string]$Reader, [string]$Admin) {
    if ([string]::IsNullOrWhiteSpace($Reader) -or [string]::IsNullOrWhiteSpace($Admin) -or
        $Reader -ceq $Admin) {
        throw 'isolated reference reader and administrator identities must be distinct'
    }
}

function Assert-AdminIdentityBoundary([int]$AnonymousStatus, [int]$AdminStatus) {
    if ($AnonymousStatus -notin @(401, 403) -or $AdminStatus -lt 200 -or $AdminStatus -gt 299) {
        throw 'isolated administrator identity boundary did not separate anonymous access'
    }
}

function Get-BoundedHttpStatus([Uri]$Uri, [AllowNull()][string]$Authorization) {
    $handler = [Net.Http.SocketsHttpHandler]::new()
    $handler.ConnectTimeout = [TimeSpan]::FromSeconds(3)
    $handler.AllowAutoRedirect = $false
    $handler.UseProxy = $false
    $client = [Net.Http.HttpClient]::new($handler)
    $client.Timeout = [TimeSpan]::FromSeconds(10)
    $request = [Net.Http.HttpRequestMessage]::new([Net.Http.HttpMethod]::Get, $Uri)
    try {
        if (-not [string]::IsNullOrWhiteSpace($Authorization)) {
            [void]$request.Headers.TryAddWithoutValidation('Authorization', $Authorization)
        }
        $response = $client.Send($request, [Net.Http.HttpCompletionOption]::ResponseHeadersRead)
        try { return [int]$response.StatusCode } finally { $response.Dispose() }
    } finally {
        $request.Dispose()
        $client.Dispose()
        $handler.Dispose()
    }
}

function Assert-EndpointBinding(
    [string]$Reference,
    [string]$NormalReference,
    [int]$PublishedPort
) {
    $referenceUri = $null
    $normalUri = $null
    if (-not [Uri]::TryCreate($Reference, [UriKind]::Absolute, [ref]$referenceUri) -or
        -not [Uri]::TryCreate($NormalReference, [UriKind]::Absolute, [ref]$normalUri)) {
        throw 'reference endpoint is not an absolute URI'
    }
    if ($referenceUri.Scheme -notin @('http', 'https') -or
        $referenceUri.Host -notin @('127.0.0.1', 'localhost', '::1') -or
        $referenceUri.Port -ne $PublishedPort -or
        $referenceUri.AbsolutePath.TrimEnd('/') -cne '/geoserver' -or
        $referenceUri.AbsoluteUri.TrimEnd('/') -ceq $normalUri.AbsoluteUri.TrimEnd('/')) {
        throw 'task-local reference is not bound to the isolated GeoServer endpoint'
    }
}

function Invoke-SelfTest {
    Assert-DistinctTaskEnvironment 'C:\isolated\wfs10.env' 'C:\project\.env'
    $envRejected = $false
    try { Assert-DistinctTaskEnvironment 'C:\project\.env' 'C:\project\.env' } catch {
        $envRejected = $true
    }
    if (-not $envRejected) { throw 'live readiness accepted the normal project environment' }
    Write-Output 'WFS10_CITE_LIVE_TASK_ENV_SELF_TEST=PASS'

    Assert-EndpointBinding 'http://127.0.0.1:18080/geoserver' `
        'http://127.0.0.1:18090/geoserver' 18080
    $endpointRejected = $false
    try {
        Assert-EndpointBinding 'http://127.0.0.1:18090/geoserver' `
            'http://127.0.0.1:18090/geoserver' 18080
    } catch { $endpointRejected = $true }
    if (-not $endpointRejected) { throw 'live readiness accepted a non-isolated endpoint' }
    Write-Output 'WFS10_CITE_LIVE_ENDPOINT_BINDING_SELF_TEST=PASS'

    Assert-DistinctIdentities 'reader-selftest' 'admin-selftest'
    $identityRejected = $false
    try { Assert-DistinctIdentities 'same-selftest' 'same-selftest' } catch {
        $identityRejected = $true
    }
    if (-not $identityRejected) { throw 'live readiness accepted conflated identities' }
    Write-Output 'WFS10_CITE_LIVE_IDENTITY_SELF_TEST=PASS'
    Assert-AdminIdentityBoundary 401 200
    $adminBoundaryRejected = $false
    try { Assert-AdminIdentityBoundary 200 200 } catch { $adminBoundaryRejected = $true }
    if (-not $adminBoundaryRejected) {
        throw 'live readiness accepted anonymous administrator access'
    }
    Write-Output 'WFS10_CITE_LIVE_ADMIN_BOUNDARY_SELF_TEST=PASS'
    Write-Output 'WFS10_CITE_ISOLATED_LIVE_READINESS_SELF_TEST=PASS'
}

if ($SelfTest) {
    Invoke-SelfTest
    exit 0
}

Assert-DistinctTaskEnvironment $EnvFile $normalEnvFile
$taskItem = Get-Item -LiteralPath $EnvFile -Force -ErrorAction Stop
if ($taskItem.PSIsContainer -or $null -ne $taskItem.LinkType -or
    $taskItem.Length -le 0 -or $taskItem.Length -gt 64KB) {
    throw 'isolated task-local environment is not a bounded regular file'
}
if (-not (Test-Path -LiteralPath $normalEnvFile -PathType Leaf)) {
    throw 'normal project environment is missing'
}
$reference = Get-FileSetting $EnvFile 'REFERENCE_URL'
$reader = Get-FileSetting $EnvFile 'REFERENCE_READER_AUTHORIZATION'
$admin = Get-FileSetting $EnvFile 'REFERENCE_ADMIN_AUTHORIZATION'
$normalReference = Get-FileSetting $normalEnvFile 'REFERENCE_URL'
$source = Get-FileSetting $normalEnvFile 'GEOSERVER_SOURCE'
if ([string]::IsNullOrWhiteSpace($reference)) { throw 'REFERENCE_URL is missing' }
if ([string]::IsNullOrWhiteSpace($normalReference)) { throw 'normal REFERENCE_URL is missing' }
if ([string]::IsNullOrWhiteSpace($source)) { throw 'GEOSERVER_SOURCE is missing' }
Assert-DistinctIdentities $reader $admin

$citeRoot = Join-Path $source 'build/cite'
$baseCompose = Join-Path $citeRoot 'compose.yml'
$overrideCompose = Join-Path $citeRoot 'wfs10/compose.override.yml'
Push-Location $citeRoot
try {
    $runningText = (& docker compose -p $ProjectName -f $baseCompose -f $overrideCompose `
            ps --status running --services 2>$null | Out-String)
    if ($LASTEXITCODE -ne 0) { throw 'isolated running-service inspection failed' }
    $portText = (& docker compose -p $ProjectName -f $baseCompose -f $overrideCompose `
            port geoserver 8080 2>$null | Out-String)
    if ($LASTEXITCODE -ne 0 -or $portText -notmatch ':(\d{1,5})\s*$') {
        throw 'isolated GeoServer published-port inspection failed'
    }
    $publishedPort = [int]$Matches[1]
} finally {
    Pop-Location
}
$running = @($runningText -split '\r?\n' |
    Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Sort-Object)
$expected = @('geoserver', 'postgres')
if ($running.Count -ne $expected.Count -or
    @(Compare-Object $running $expected -SyncWindow 0).Count -ne 0) {
    throw 'isolated running service set is not exactly GeoServer and PostgreSQL'
}
Assert-EndpointBinding $reference $normalReference $publishedPort
$adminUri = [Uri]::new($reference.TrimEnd('/') + '/rest/about/version.json')
$anonymousAdminStatus = Get-BoundedHttpStatus $adminUri $null
$adminStatus = Get-BoundedHttpStatus $adminUri $admin
Assert-AdminIdentityBoundary $anonymousAdminStatus $adminStatus

$names = @('REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION', 'REFERENCE_ADMIN_AUTHORIZATION')
$isolatedValues = @($reference, $reader, $admin)
$saved = @{}
for ($index = 0; $index -lt $names.Count; $index++) {
    $saved[$names[$index]] = [Environment]::GetEnvironmentVariable($names[$index], 'Process')
    [Environment]::SetEnvironmentVariable($names[$index], $isolatedValues[$index], 'Process')
}
try {
    $validator = Join-Path $PSScriptRoot 'test-wfs10-cite-standard-fixture.ps1'
    $liveOutput = (& pwsh -NoProfile -File $validator -EnvFile $EnvFile `
            -LiveReference 2>&1 | Out-String)
    $liveExit = $LASTEXITCODE
} finally {
    foreach ($name in $names) {
        [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process')
    }
}
if ($liveExit -ne 0 -or
    $liveOutput -notmatch 'WFS10_CITE_LIVE_PRESENT_COUNT=10' -or
    $liveOutput -notmatch 'WFS10_CITE_LIVE_MISSING_COUNT=0' -or
    $liveOutput -notmatch 'WFS10_CITE_LIVE_FIXTURE_GATE=PASS') {
    throw 'isolated WFS 1.0 live fixture did not reach exact 10/10 readiness'
}
Write-Output "WFS10_CITE_LIVE_RUNNING_SERVICE_COUNT=$($expected.Count)"
Write-Output 'WFS10_CITE_LIVE_PRESENT_COUNT=10'
Write-Output 'WFS10_CITE_LIVE_MISSING_COUNT=0'
Write-Output 'WFS10_CITE_LIVE_ADMIN_BOUNDARY=PASS'
Write-Output 'WFS10_CITE_ISOLATED_LIVE_READINESS_GATE=PASS'

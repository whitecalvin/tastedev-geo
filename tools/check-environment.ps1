param([string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'))
$ErrorActionPreference = 'Stop'
function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            [Environment]::SetEnvironmentVariable($Name, $value, 'Process')
            return $value
        }
    }
    return $null
}
function Get-ReferenceFailureKind([Exception]$Exception) {
    $current = $Exception
    for ($depth = 0; $depth -lt 8 -and $null -ne $current; $depth++) {
        if ($current -is [System.Threading.Tasks.TaskCanceledException] -or
            $current -is [TimeoutException]) { return 'TIMEOUT' }
        if ($current -is [System.Net.Sockets.SocketException]) {
            switch ($current.SocketErrorCode) {
                ([System.Net.Sockets.SocketError]::HostNotFound) { return 'DNS_FAILURE' }
                ([System.Net.Sockets.SocketError]::NoData) { return 'DNS_FAILURE' }
                ([System.Net.Sockets.SocketError]::TryAgain) { return 'DNS_FAILURE' }
                ([System.Net.Sockets.SocketError]::ConnectionRefused) { return 'CONNECTION_REFUSED' }
                ([System.Net.Sockets.SocketError]::TimedOut) { return 'TIMEOUT' }
                ([System.Net.Sockets.SocketError]::AccessDenied) { return 'ACCESS_DENIED' }
            }
        }
        $current = $current.InnerException
    }
    return 'TRANSPORT_FAILURE'
}
$requiredRoles = @(
    'REFERENCE_READER_AUTHORIZATION',
    'REFERENCE_ADMIN_AUTHORIZATION',
    'TASTEGEO_DIFF_READER_TOKEN',
    'TASTEGEO_DIFF_ADMIN_TOKEN'
)
$required = @(
    'GEOSERVER_SOURCE', 'RUST_PROJECT', 'TARGET_VERSION', 'REFERENCE_URL',
    'GEOSERVER_DATA_DIR', 'POSTGIS_URL'
) + $requiredRoles
$missing = @($required | Where-Object { [string]::IsNullOrWhiteSpace((Get-Setting $_)) })
$failed = $missing.Count -gt 0
foreach ($name in $required) { Write-Output "ENV $name $(if ($missing -contains $name) {'MISSING'} else {'PRESENT'})" }
$referenceIdentitiesDistinct = $missing -notcontains 'REFERENCE_READER_AUTHORIZATION' -and
    $missing -notcontains 'REFERENCE_ADMIN_AUTHORIZATION' -and
    (Get-Setting 'REFERENCE_READER_AUTHORIZATION') -cne
        (Get-Setting 'REFERENCE_ADMIN_AUTHORIZATION')
$candidateIdentitiesDistinct = $missing -notcontains 'TASTEGEO_DIFF_READER_TOKEN' -and
    $missing -notcontains 'TASTEGEO_DIFF_ADMIN_TOKEN' -and
    (Get-Setting 'TASTEGEO_DIFF_READER_TOKEN') -cne
        (Get-Setting 'TASTEGEO_DIFF_ADMIN_TOKEN')
Write-Output "ROLE_REFERENCE_IDENTITIES_DISTINCT=$referenceIdentitiesDistinct"
Write-Output "ROLE_CANDIDATE_IDENTITIES_DISTINCT=$candidateIdentitiesDistinct"
if (-not $referenceIdentitiesDistinct -or -not $candidateIdentitiesDistinct) { $failed = $true }
foreach ($name in 'GEOSERVER_SOURCE','RUST_PROJECT','GEOSERVER_DATA_DIR') {
    $path = Get-Setting $name
    $exists = $path -and (Test-Path -LiteralPath $path -PathType Container)
    $readable = $false
    if ($exists) { try { Get-ChildItem -LiteralPath $path -Force | Select-Object -First 1 | Out-Null; $readable = $true } catch {} }
    $writable = 'N/A'
    if ($name -eq 'RUST_PROJECT' -and $exists) {
        $probe = Join-Path $path ('.write-probe-' + [guid]::NewGuid().ToString('N'))
        try { [IO.File]::WriteAllText($probe, 'probe'); Remove-Item -LiteralPath $probe -Force; $writable = 'YES' } catch { $writable = 'NO' }
    }
    if (-not $exists -or -not $readable -or ($name -eq 'RUST_PROJECT' -and $writable -ne 'YES')) { $failed = $true }
    Write-Output "PATH $name EXISTS=$exists READABLE=$readable WRITABLE=$writable"
}
$reference = Get-Setting 'REFERENCE_URL'
$httpHandler = [Net.Http.SocketsHttpHandler]::new()
$httpHandler.ConnectTimeout = [TimeSpan]::FromSeconds(3)
$httpClient = [Net.Http.HttpClient]::new($httpHandler)
$httpClient.Timeout = [TimeSpan]::FromSeconds(5)
$response = $null
try {
    $response = $httpClient.GetAsync($reference).GetAwaiter().GetResult()
    Write-Output "REFERENCE_URL REACHABLE HTTP_STATUS=$([int]$response.StatusCode)"
} catch {
    Write-Output "REFERENCE_URL UNREACHABLE $(Get-ReferenceFailureKind $_.Exception)"
    $failed = $true
} finally {
    if ($null -ne $response) { $response.Dispose() }
    $httpClient.Dispose()
    $httpHandler.Dispose()
}
if (Get-Command psql -ErrorAction SilentlyContinue) {
    $env:PGCONNECT_TIMEOUT = '5'
    & psql (Get-Setting 'POSTGIS_URL') -X -q -t -A -c 'SELECT 1' 2>$null | Out-Null
    if ($LASTEXITCODE -eq 0) { Write-Output 'POSTGIS REACHABLE' } else { Write-Output 'POSTGIS UNREACHABLE'; $failed = $true }
} else {
    $driverRoot = Join-Path $env:USERPROFILE '.m2\repository\org\postgresql\postgresql'
    $driver = if (Test-Path $driverRoot) {
        Get-ChildItem -LiteralPath $driverRoot -Recurse -Filter 'postgresql-*.jar' |
            Where-Object { $_.BaseName -match '^postgresql-\d+(?:\.\d+)+$' } |
            Sort-Object LastWriteTime -Descending |
            Select-Object -First 1
    }
    $checker = Join-Path $PSScriptRoot 'CheckPostgis.java'
    if ($driver -and (Get-Command java -ErrorAction SilentlyContinue) -and (Test-Path $checker)) {
        & java -cp $driver.FullName $checker 2>$null
        switch ($LASTEXITCODE) {
            0 { Write-Output 'POSTGIS REACHABLE' }
            10 { Write-Output 'POSTGIS UNREACHABLE CONNECTION_FAILURE'; $failed = $true }
            11 { Write-Output 'POSTGIS UNREACHABLE AUTHENTICATION_FAILURE'; $failed = $true }
            12 { Write-Output 'POSTGIS UNREACHABLE DATABASE_NOT_FOUND'; $failed = $true }
            13 { Write-Output 'POSTGIS UNREACHABLE EXTENSION_NOT_AVAILABLE'; $failed = $true }
            14 { Write-Output 'POSTGIS UNREACHABLE HOST_NOT_RESOLVED'; $failed = $true }
            15 { Write-Output 'POSTGIS UNREACHABLE CONNECTION_REFUSED'; $failed = $true }
            16 { Write-Output 'POSTGIS UNREACHABLE CONNECTION_TIMEOUT'; $failed = $true }
            default { Write-Output 'POSTGIS UNREACHABLE UNKNOWN_FAILURE'; $failed = $true }
        }
    } else { Write-Output 'POSTGIS NOT_TESTED_CLIENT_UNAVAILABLE'; $failed = $true }
}
if ($failed) { exit 2 }

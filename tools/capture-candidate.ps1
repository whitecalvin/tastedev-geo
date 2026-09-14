param(
    [string]$RequestManifest = (Join-Path $PSScriptRoot '..\tests\fixtures\requests\core-baseline.json'),
    [string]$OutputRoot = (Join-Path $PSScriptRoot '..\target\live-differential\candidate'),
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [ValidateRange(1024, 65535)][int]$Port = 18081,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 120,
    [ValidateSet('', 'reader', 'administrator')][string]$AuthenticatedRole = ''
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root

function Import-SafeEnvironment {
    $allowedVariables = @(
        'GEOSERVER_DATA_DIR',
        'POSTGIS_URL',
        'TASTEGEO_DIFF_READER_TOKEN',
        'TASTEGEO_DIFF_ADMIN_TOKEN'
    )
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match '^\s*(?:export\s+)?([A-Z][A-Z0-9_]*)\s*=\s*(.*)$') {
            $name = $Matches[1]
            if ($name -notin $allowedVariables) { continue }
            if (-not [string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($name, 'Process'))) { continue }
            $value = $Matches[2].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            [Environment]::SetEnvironmentVariable($name, $value, 'Process')
        }
    }
}

Import-SafeEnvironment
foreach ($required in 'GEOSERVER_DATA_DIR','POSTGIS_URL') {
    if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($required, 'Process'))) {
        throw "$required is missing"
    }
}
function Get-BoundedToken([string]$Name) {
    $value = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$Name is missing" }
    if ($value.Length -gt 8192 -or $value -match '[\x00-\x20\x7f]') {
        throw "$Name is invalid"
    }
    return $value
}

$authorizationTokenVariable = ''
$readerToken = $null
$adminToken = $null
if ($AuthenticatedRole -in @('reader', 'administrator')) {
    $readerToken = Get-BoundedToken 'TASTEGEO_DIFF_READER_TOKEN'
    $authorizationTokenVariable = 'TASTEGEO_DIFF_READER_TOKEN'
}
if ($AuthenticatedRole -eq 'administrator') {
    $adminToken = Get-BoundedToken 'TASTEGEO_DIFF_ADMIN_TOKEN'
    if ($readerToken -ceq $adminToken) { throw 'reader and administrator credentials must be distinct' }
    $authorizationTokenVariable = 'TASTEGEO_DIFF_ADMIN_TOKEN'
}

$candidateUrl = "http://127.0.0.1:$Port"
[Environment]::SetEnvironmentVariable('CANDIDATE_URL', $candidateUrl, 'Process')

$boundBinary = [Environment]::GetEnvironmentVariable('TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
$boundBinaryDigest = [Environment]::GetEnvironmentVariable(
    'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', 'Process')
if ([string]::IsNullOrWhiteSpace($boundBinary) -and
    [string]::IsNullOrWhiteSpace($boundBinaryDigest)) {
    & cargo build --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-server --quiet
    if ($LASTEXITCODE -ne 0) { throw 'candidate build failed' }
    $binary = Join-Path $rust 'target\debug\tastegeo-server.exe'
} else {
    if ([string]::IsNullOrWhiteSpace($boundBinary) -or
        $boundBinaryDigest -notmatch '^sha256:[0-9a-f]{64}$') {
        throw 'release candidate binary binding is incomplete'
    }
    $binary = [IO.Path]::GetFullPath($boundBinary)
    $binaryItem = Get-Item -LiteralPath $binary -Force -ErrorAction Stop
    if ($binaryItem.PSIsContainer -or $null -ne $binaryItem.LinkType -or
        $binaryItem.Length -le 0 -or $binaryItem.Length -gt 256MB) {
        throw 'release candidate binary is not a bounded regular file'
    }
    $actualBinaryDigest = 'sha256:' + (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualBinaryDigest -cne $boundBinaryDigest) {
        throw 'release candidate binary digest differs from the requested binding'
    }
}
$scratch = Join-Path $root 'target\live-differential'
New-Item -ItemType Directory -Path $scratch -Force | Out-Null
$start = [Diagnostics.ProcessStartInfo]::new()
Reset-OwnedCandidateEnvironment $start
$start.FileName = $binary
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$Port"
$start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$candidateUrl/ows"
if ($AuthenticatedRole -in @('reader', 'administrator')) {
    $start.Environment['GEOSERVER_RS_BEARER_TOKEN'] = $readerToken
}
if ($AuthenticatedRole -eq 'administrator') {
    $start.Environment['GEOSERVER_RS_ADMIN_BEARER_TOKEN'] = $adminToken
}
$start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = $(if ($AuthenticatedRole -eq '') { 'true' } else { 'false' })
$process = [Diagnostics.Process]::new()
$process.StartInfo = $start
if (-not $process.Start()) { throw 'candidate process start failed' }
try {
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($process.HasExited) { throw 'candidate exited during startup' }
        try {
            $response = Invoke-WebRequest -Uri "$candidateUrl/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -eq 200) { $ready = $true; break }
        } catch { }
        Start-Sleep -Milliseconds 200
    }
    if (-not $ready) { throw 'candidate readiness timeout' }
    & (Join-Path $PSScriptRoot 'capture-reference.ps1') `
        -RequestManifest $RequestManifest `
        -OutputRoot $OutputRoot `
        -EnvFile $EnvFile `
        -BaseUrlVariable CANDIDATE_URL `
        -AuthorizationTokenVariable $authorizationTokenVariable
    if ($LASTEXITCODE -ne 0) { throw 'candidate capture failed' }
} finally {
    if (-not $process.HasExited) {
        Stop-Process -Id $process.Id
        $process.WaitForExit(5000) | Out-Null
    }
    $readerToken = $null
    $adminToken = $null
}

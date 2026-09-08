param(
    [ValidateSet('differential', 'ogc-verification', 'component-verification', 'all')]
    [string]$Profile = 'differential',
    [string]$EnvFile = '',
    [switch]$EnvironmentFileOnly,
    [switch]$CheckConnectivity,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot

function Get-RequiredNames([string]$SelectedProfile) {
    $profiles = @{
        'differential' = @(
            'TARGET_VERSION', 'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION',
            'REFERENCE_ADMIN_AUTHORIZATION', 'POSTGIS_URL', 'GEOSERVER_DATA_DIR',
            'TASTEGEO_DIFF_READER_TOKEN', 'TASTEGEO_DIFF_ADMIN_TOKEN'
        )
        'ogc-verification' = @(
            'TASTEGEO_OGC_CITE_SSH_PUBLIC_KEY_PATH',
            'TASTEGEO_OGC_CITE_SSH_PRINCIPAL'
        )
        'component-verification' = @(
            'TASTEGEO_COMPONENT_SSH_PUBLIC_KEY_PATH',
            'TASTEGEO_COMPONENT_SSH_PRINCIPAL'
        )
    }
    if ($SelectedProfile -eq 'all') {
        return @($profiles.Values | ForEach-Object { $_ } | Sort-Object -Unique)
    }
    return @($profiles[$SelectedProfile])
}

function Read-BoundedEnvironmentFile([string]$Path) {
    $values = @{}
    if ([string]::IsNullOrWhiteSpace($Path)) { return $values }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or $item.Length -gt 1MB) {
        throw 'ENV_FILE_INVALID'
    }
    foreach ($line in Get-Content -LiteralPath $item.FullName -Encoding UTF8) {
        if ($line -match '^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$') {
            $name = $Matches[1]
            if ($values.ContainsKey($name)) { throw "DUPLICATE_ENV=$name" }
            $value = $Matches[2].Trim()
            if ($value.Length -ge 2 -and
                (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                 ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            $values[$name] = $value
        }
    }
    return $values
}

function Resolve-EnvironmentFile([string]$ExplicitPath) {
    if (-not [string]::IsNullOrWhiteSpace($ExplicitPath)) {
        if (-not (Test-Path -LiteralPath $ExplicitPath -PathType Leaf)) {
            throw 'ENV_FILE_MISSING'
        }
        return (Resolve-Path -LiteralPath $ExplicitPath).Path
    }
    $candidates = @(
        (Join-Path $rust '.env'),
        (Join-Path (Split-Path -Parent $rust) '.env')
    ) | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
        ForEach-Object { (Resolve-Path -LiteralPath $_).Path } | Sort-Object -Unique
    if ($candidates.Count -gt 1) { throw 'ENV_FILE_AMBIGUOUS' }
    if ($candidates.Count -eq 1) { return $candidates[0] }
    return ''
}

function Get-PrivateSetting([string]$Name, [hashtable]$FileValues, [bool]$FileOnly) {
    if (-not $FileOnly) {
        foreach ($scope in @('Process', 'User', 'Machine')) {
            $current = [Environment]::GetEnvironmentVariable($Name, $scope)
            if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
        }
    }
    if ($FileValues.ContainsKey($Name)) { return [string]$FileValues[$Name] }
    return $null
}

function Test-Setting([string]$Name, [string]$Value) {
    if ($Value.Length -gt 8192 -or $Value.Contains("`r") -or $Value.Contains("`n")) {
        return $false
    }
    switch ($Name) {
        'TARGET_VERSION' { return $Value -match '^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$' }
        'REFERENCE_URL' {
            $uri = $null
            return [Uri]::TryCreate($Value, [UriKind]::Absolute, [ref]$uri) -and
                $uri.Scheme -in @('http', 'https') -and [string]::IsNullOrEmpty($uri.UserInfo) -and
                [string]::IsNullOrEmpty($uri.Query) -and
                [string]::IsNullOrEmpty($uri.Fragment)
        }
        'POSTGIS_URL' {
            $uri = $null
            if (-not ([Uri]::TryCreate($Value, [UriKind]::Absolute, [ref]$uri) -and
                    $uri.Scheme -in @('postgres', 'postgresql') -and
                    [string]::IsNullOrEmpty($uri.Fragment) -and
                    -not [string]::IsNullOrWhiteSpace($uri.Host) -and
                    $uri.AbsolutePath.Length -gt 1)) {
                return $false
            }
            try {
                $null = ConvertFrom-PostgisUrl $Value
                return $true
            } catch {
                return $false
            }
        }
        'GEOSERVER_DATA_DIR' { return Test-Path -LiteralPath $Value -PathType Container }
        { $_ -match '_AUTHORIZATION$' } { return $Value -match '^(?:Basic|Bearer)\s+\S+$' }
        { $_ -match '_SSH_PUBLIC_KEY_PATH$' } { return Test-Path -LiteralPath $Value -PathType Leaf }
        { $_ -match '_SSH_PRINCIPAL$' } { return $Value -match '^[A-Za-z0-9@._+-]{1,255}$' }
        default { return $Value.Length -ge 8 }
    }
}

function ConvertFrom-PostgisUrl([string]$Connection) {
    $uri = [Uri]$Connection
    $result = @{
        PGHOST = $uri.Host
        PGDATABASE = [Uri]::UnescapeDataString($uri.AbsolutePath.TrimStart('/'))
        PGCONNECT_TIMEOUT = '5'
    }
    if (-not $uri.IsDefaultPort) { $result.PGPORT = [string]$uri.Port }
    if (-not [string]::IsNullOrWhiteSpace($uri.UserInfo)) {
        $parts = $uri.UserInfo.Split(':', 2)
        $result.PGUSER = [Uri]::UnescapeDataString($parts[0])
        if ($parts.Count -eq 2) { $result.PGPASSWORD = [Uri]::UnescapeDataString($parts[1]) }
    }

    $queryMap = @{
        application_name = 'PGAPPNAME'
        options = 'PGOPTIONS'
        sslcert = 'PGSSLCERT'
        sslkey = 'PGSSLKEY'
        sslmode = 'PGSSLMODE'
        sslrootcert = 'PGSSLROOTCERT'
    }
    foreach ($part in $uri.Query.TrimStart('?').Split('&', [StringSplitOptions]::RemoveEmptyEntries)) {
        $pair = $part.Split('=', 2)
        $key = [Uri]::UnescapeDataString($pair[0]).ToLowerInvariant()
        if (-not $queryMap.ContainsKey($key) -or $pair.Count -ne 2) {
            throw 'POSTGIS_URL_QUERY_UNSUPPORTED'
        }
        $result[$queryMap[$key]] = [Uri]::UnescapeDataString($pair[1])
    }
    return $result
}

function Invoke-ReferenceProbe([hashtable]$Settings) {
    $handler = [Net.Http.SocketsHttpHandler]::new()
    $handler.AllowAutoRedirect = $false
    $handler.ConnectTimeout = [TimeSpan]::FromSeconds(5)
    $client = [Net.Http.HttpClient]::new($handler)
    $client.Timeout = [TimeSpan]::FromSeconds(15)
    try {
        $endpoint = ([string]$Settings.REFERENCE_URL).TrimEnd('/') +
            '/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0'
        $request = [Net.Http.HttpRequestMessage]::new(
            [Net.Http.HttpMethod]::Get,
            [Uri]$endpoint)
        try {
            if (-not $request.Headers.TryAddWithoutValidation(
                    'Authorization', [string]$Settings.REFERENCE_READER_AUTHORIZATION)) {
                return $false
            }
            $response = $client.SendAsync(
                $request,
                [Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
            try { return [int]$response.StatusCode -eq 200 } finally { $response.Dispose() }
        } finally { $request.Dispose() }
    } catch {
        return $false
    } finally {
        $client.Dispose()
        $handler.Dispose()
    }
}

function Invoke-PostgisProbe([string]$Connection) {
    $psql = Get-Command psql -ErrorAction SilentlyContinue
    if (-not $psql) { return 'TOOL_MISSING' }
    $process = $null
    try {
        $settings = ConvertFrom-PostgisUrl $Connection
        $start = [Diagnostics.ProcessStartInfo]::new()
        $start.FileName = $psql.Source
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        foreach ($argument in @('-X', '-A', '-t', '-q', '-c', 'SELECT 1')) {
            $start.ArgumentList.Add($argument)
        }
        foreach ($name in $settings.Keys) {
            $start.Environment[$name] = [string]$settings[$name]
        }
        $process = [Diagnostics.Process]::new()
        $process.StartInfo = $start
        if (-not $process.Start()) { return 'FAIL' }
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (-not $process.WaitForExit(15000)) {
            $process.Kill($true)
            $process.WaitForExit()
            $null = $stdout.GetAwaiter().GetResult()
            $null = $stderr.GetAwaiter().GetResult()
            return 'FAIL'
        }
        $result = $stdout.GetAwaiter().GetResult().Trim()
        $null = $stderr.GetAwaiter().GetResult()
        if ($process.ExitCode -eq 0 -and $result -ceq '1') { return 'PASS' }
        return 'FAIL'
    } catch {
        return 'FAIL'
    } finally {
        if ($null -ne $process) { $process.Dispose() }
    }
}

function Test-ConnectivityDecision([string]$ReferenceResult, [string]$PostgisResult) {
    return $ReferenceResult -ceq 'PASS' -and $PostgisResult -ceq 'PASS'
}

function Invoke-SelfTest {
    $temporary = Join-Path ([IO.Path]::GetTempPath()) `
        ("tastegeo-release-env-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    try {
        $data = Join-Path $temporary 'data'
        [IO.Directory]::CreateDirectory($data) | Out-Null
        $publicKey = Join-Path $temporary 'release-key.pub'
        [IO.File]::WriteAllText($publicKey, 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAITestKeyOnly release-test',
            [Text.UTF8Encoding]::new($false))
        $secret = 'never-print-this-secret-value'
        $settings = @{
            TARGET_VERSION = '1.0.0'
            REFERENCE_URL = 'https://example.invalid/geoserver/'
            REFERENCE_READER_AUTHORIZATION = "Bearer $secret"
            REFERENCE_ADMIN_AUTHORIZATION = "Bearer $secret"
            POSTGIS_URL = "postgresql://user:$secret@example.invalid/database"
            GEOSERVER_DATA_DIR = $data
            TASTEGEO_DIFF_READER_TOKEN = $secret
            TASTEGEO_DIFF_ADMIN_TOKEN = $secret
            TASTEGEO_OGC_CITE_SSH_PUBLIC_KEY_PATH = $publicKey
            TASTEGEO_OGC_CITE_SSH_PRINCIPAL = 'ogc-release@test'
            TASTEGEO_COMPONENT_SSH_PUBLIC_KEY_PATH = $publicKey
            TASTEGEO_COMPONENT_SSH_PRINCIPAL = 'component-release@test'
        }
        foreach ($name in Get-RequiredNames 'all') {
            if (-not (Test-Setting $name ([string]$settings[$name]))) {
                throw "self-test valid setting rejected: $name"
            }
        }
        $postgresEnvironment = ConvertFrom-PostgisUrl ([string]$settings.POSTGIS_URL)
        if ($postgresEnvironment.PGPASSWORD -cne $secret -or
            $postgresEnvironment.PGDATABASE -cne 'database') {
            throw 'self-test PostGIS environment conversion failed'
        }
        if (Test-Setting 'POSTGIS_URL' ($settings.POSTGIS_URL + '?connect_timeout=999')) {
            throw 'self-test accepted a caller-controlled PostGIS timeout'
        }
        if (Test-Setting 'REFERENCE_URL' 'https://example.invalid/path?query=value') {
            throw 'self-test accepted a queried reference base URL'
        }
        if (-not (Test-ConnectivityDecision 'PASS' 'PASS') -or
            (Test-ConnectivityDecision 'FAIL' 'PASS') -or
            (Test-ConnectivityDecision 'PASS' 'FAIL') -or
            (Test-ConnectivityDecision 'PASS' 'TOOL_MISSING')) {
            throw 'self-test accepted incomplete connectivity'
        }
        $missing = @{} + $settings
        $missing.Remove('POSTGIS_URL')
        if ($missing.ContainsKey('POSTGIS_URL')) { throw 'self-test removal failed' }
        $bad = @{} + $settings
        $bad.GEOSERVER_DATA_DIR = Join-Path $temporary 'missing'
        if (Test-Setting 'GEOSERVER_DATA_DIR' ([string]$bad.GEOSERVER_DATA_DIR)) {
            throw 'self-test missing path accepted'
        }
        Write-Output 'RELEASE_ENVIRONMENT_PREFLIGHT_SELF_TEST=PASS'
        Write-Output 'RELEASE_ENVIRONMENT_CONNECTIVITY_DECISION_SELF_TEST=PASS'
    } finally {
        if (Test-Path -LiteralPath $temporary) { [IO.Directory]::Delete($temporary, $true) }
    }
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

$resolvedFile = Resolve-EnvironmentFile $EnvFile
$fileValues = Read-BoundedEnvironmentFile $resolvedFile
$required = @(Get-RequiredNames $Profile)
$settings = @{}
$missing = [Collections.Generic.List[string]]::new()
$invalid = [Collections.Generic.List[string]]::new()
foreach ($name in $required) {
    $value = Get-PrivateSetting $name $fileValues ([bool]$EnvironmentFileOnly)
    if ([string]::IsNullOrWhiteSpace($value)) {
        $missing.Add($name)
    } elseif (-not (Test-Setting $name $value)) {
        $invalid.Add($name)
    } else {
        $settings[$name] = $value
    }
}
if ($missing.Count -gt 0) {
    foreach ($name in $missing) { Write-Output "MISSING_ENV=$name" }
    exit 2
}
if ($invalid.Count -gt 0) {
    foreach ($name in $invalid) { Write-Output "INVALID_ENV=$name" }
    exit 3
}

Write-Output "RELEASE_ENVIRONMENT_PROFILE=$Profile"
Write-Output "RELEASE_ENVIRONMENT_REQUIRED_COUNT=$($required.Count)"
Write-Output "RELEASE_ENVIRONMENT_FILE_PRESENT=$(-not [string]::IsNullOrWhiteSpace($resolvedFile))"
if ($CheckConnectivity -and $Profile -in @('differential', 'all')) {
    $referenceResult = if (Invoke-ReferenceProbe $settings) { 'PASS' } else { 'FAIL' }
    $postgisResult = Invoke-PostgisProbe ([string]$settings.POSTGIS_URL)
    Write-Output "REFERENCE_CONNECTIVITY=$referenceResult"
    Write-Output "POSTGIS_CONNECTIVITY=$postgisResult"
    if (-not (Test-ConnectivityDecision $referenceResult $postgisResult)) {
        Write-Output 'RELEASE_ENVIRONMENT_PREFLIGHT=FAIL'
        exit 4
    }
}
Write-Output 'RELEASE_ENVIRONMENT_PREFLIGHT=PASS'

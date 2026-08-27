param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [ValidateRange(5, 60)][int]$ObservationTimeoutSeconds = 20,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$maximumEnvironmentBytes = 1MB
$fixtureRelation = 'tastegeo_diff.postgis_fixture'
$featureType = 'tastegeo_diff:postgis_fixture'

function Read-BoundedEnvironmentFile([string]$Path) {
    $values = @{}
    if ([string]::IsNullOrWhiteSpace($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $values }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or $item.Length -gt $maximumEnvironmentBytes) {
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

function Get-Setting([string]$Name, [hashtable]$FileValues) {
    foreach ($scope in @('Process', 'User', 'Machine')) {
        $value = [Environment]::GetEnvironmentVariable($Name, $scope)
        if (-not [string]::IsNullOrWhiteSpace($value)) { return $value }
    }
    if ($FileValues.ContainsKey($Name) -and
        -not [string]::IsNullOrWhiteSpace([string]$FileValues[$Name])) {
        return [string]$FileValues[$Name]
    }
    throw "MISSING_ENV=$Name"
}

function ConvertFrom-PostgisUrl([string]$Connection) {
    $uri = [Uri]$Connection
    if (-not $uri.IsAbsoluteUri -or $uri.Scheme -notin @('postgres', 'postgresql') -or
        [string]::IsNullOrWhiteSpace($uri.Host) -or
        [string]::IsNullOrWhiteSpace($uri.AbsolutePath.TrimStart('/'))) {
        throw 'POSTGIS_URL_INVALID'
    }
    $result = @{
        PGHOST = $uri.Host
        PGDATABASE = [Uri]::UnescapeDataString($uri.AbsolutePath.TrimStart('/'))
        PGCONNECT_TIMEOUT = '5'
        PGAPPNAME = 'tastegeo-diff016-observer'
    }
    if (-not $uri.IsDefaultPort) { $result.PGPORT = [string]$uri.Port }
    if (-not [string]::IsNullOrWhiteSpace($uri.UserInfo)) {
        $parts = $uri.UserInfo.Split(':', 2)
        $result.PGUSER = [Uri]::UnescapeDataString($parts[0])
        if ($parts.Count -eq 2) { $result.PGPASSWORD = [Uri]::UnescapeDataString($parts[1]) }
    }
    $queryMap = @{
        application_name = 'PGAPPNAME'; options = 'PGOPTIONS'; sslcert = 'PGSSLCERT'
        sslkey = 'PGSSLKEY'; sslmode = 'PGSSLMODE'; sslrootcert = 'PGSSLROOTCERT'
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

function Get-PsqlPath {
    $command = Get-Command psql -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    $candidates = @(Get-ChildItem -LiteralPath "$env:ProgramFiles\PostgreSQL" `
            -Filter psql.exe -File -Recurse -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending)
    if ($candidates.Count -gt 0) { return $candidates[0].FullName }
    throw 'PSQL_TOOL_MISSING'
}

function New-PsqlStartInfo([string]$PsqlPath, [hashtable]$PostgresEnvironment, [string]$Sql) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $PsqlPath
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in @('-X', '-A', '-t', '-q', '-v', 'ON_ERROR_STOP=1', '-c', $Sql)) {
        $start.ArgumentList.Add($argument)
    }
    foreach ($name in $PostgresEnvironment.Keys) {
        $start.Environment[$name] = [string]$PostgresEnvironment[$name]
    }
    return $start
}

function Invoke-PsqlScalar(
    [string]$PsqlPath,
    [hashtable]$PostgresEnvironment,
    [string]$Sql
) {
    $process = [Diagnostics.Process]::new()
    try {
        $process.StartInfo = New-PsqlStartInfo $PsqlPath $PostgresEnvironment $Sql
        if (-not $process.Start()) { throw 'PSQL_PROBE_START_FAILED' }
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (-not $process.WaitForExit(10000)) {
            $process.Kill($true); $process.WaitForExit()
            $null = $stdout.GetAwaiter().GetResult(); $null = $stderr.GetAwaiter().GetResult()
            throw 'PSQL_PROBE_TIMEOUT'
        }
        $result = $stdout.GetAwaiter().GetResult().Trim()
        $null = $stderr.GetAwaiter().GetResult()
        if ($process.ExitCode -ne 0 -or $result -notmatch '^\d+$') {
            throw 'PSQL_PROBE_FAILED'
        }
        return [int64]$result
    } finally { $process.Dispose() }
}

function Start-LockHolder(
    [string]$PsqlPath,
    [hashtable]$PostgresEnvironment,
    [string]$ApplicationName
) {
    $sql = "BEGIN; LOCK TABLE $fixtureRelation IN ACCESS EXCLUSIVE MODE; " +
        "SELECT pg_sleep(90); ROLLBACK;"
    $holderEnvironment = @{} + $PostgresEnvironment
    $holderEnvironment.PGAPPNAME = $ApplicationName
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = New-PsqlStartInfo $PsqlPath $holderEnvironment $sql
    if (-not $process.Start()) { $process.Dispose(); throw 'LOCK_HOLDER_START_FAILED' }
    return $process
}

function Stop-LockHolder(
    [Diagnostics.Process]$Process,
    [string]$PsqlPath,
    [hashtable]$PostgresEnvironment,
    [string]$ApplicationName
) {
    if ($null -eq $Process) { return }
    try {
        if (-not $Process.HasExited) {
            $terminate = "SELECT count(*) FROM (SELECT pg_terminate_backend(pid) " +
                "FROM pg_stat_activity WHERE application_name = '$ApplicationName' " +
                "AND pid <> pg_backend_pid()) terminated;"
            $null = Invoke-PsqlScalar $PsqlPath $PostgresEnvironment $terminate
            if (-not $Process.WaitForExit(10000)) {
                $Process.Kill($true); $Process.WaitForExit(10000) | Out-Null
            }
        }
        $null = $Process.StandardOutput.ReadToEnd()
        $null = $Process.StandardError.ReadToEnd()
    } finally { $Process.Dispose() }
}

function Wait-LockCount(
    [string]$PsqlPath,
    [hashtable]$PostgresEnvironment,
    [bool]$Granted,
    [scriptblock]$Predicate,
    [int]$TimeoutSeconds
) {
    $grantedSql = if ($Granted) { 'TRUE' } else { 'FALSE' }
    $modeClause = if ($Granted) { "AND mode = 'AccessExclusiveLock' " } else { '' }
    $sql = "SELECT count(*) FROM pg_locks WHERE relation = " +
        "to_regclass('$fixtureRelation') $modeClause" +
        "AND granted = $grantedSql;"
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    do {
        $count = Invoke-PsqlScalar $PsqlPath $PostgresEnvironment $sql
        if (& $Predicate $count) { return $true }
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $deadline)
    return $false
}

function Get-FreePort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    try { return ([Net.IPEndPoint]$listener.LocalEndpoint).Port } finally { $listener.Stop() }
}

function New-ProbeClient([int]$TimeoutSeconds) {
    $handler = [Net.Http.SocketsHttpHandler]::new()
    $handler.AllowAutoRedirect = $false
    $handler.ConnectTimeout = [TimeSpan]::FromSeconds(5)
    $client = [Net.Http.HttpClient]::new($handler, $true)
    $client.Timeout = [TimeSpan]::FromSeconds($TimeoutSeconds)
    return $client
}

function New-AuthorizedRequest([Uri]$BaseUri, [string]$Authorization) {
    $encodedType = [Uri]::EscapeDataString($featureType)
    $path = "wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=$encodedType&RESULTTYPE=hits"
    $request = [Net.Http.HttpRequestMessage]::new(
        [Net.Http.HttpMethod]::Get, [Uri]::new($BaseUri, $path))
    if (-not $request.Headers.TryAddWithoutValidation('Authorization', $Authorization)) {
        $request.Dispose(); throw 'AUTHORIZATION_HEADER_INVALID'
    }
    return $request
}

function Start-RawAuthorizedRequest([Uri]$BaseUri, [string]$Authorization) {
    if ($Authorization.Contains("`r", [StringComparison]::Ordinal) -or
        $Authorization.Contains("`n", [StringComparison]::Ordinal)) {
        throw 'AUTHORIZATION_HEADER_INVALID'
    }
    $encodedType = [Uri]::EscapeDataString($featureType)
    $relative = "wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=$encodedType&RESULTTYPE=hits"
    $requestUri = [Uri]::new($BaseUri, $relative)
    $port = if ($requestUri.IsDefaultPort) {
        if ($requestUri.Scheme -ceq 'https') { 443 } else { 80 }
    } else { $requestUri.Port }
    $tcp = [Net.Sockets.TcpClient]::new()
    $stream = $null
    try {
        $connect = $tcp.ConnectAsync($requestUri.Host, $port)
        if (-not $connect.Wait(5000)) { throw 'RAW_REQUEST_CONNECT_TIMEOUT' }
        $stream = $tcp.GetStream()
        if ($requestUri.Scheme -ceq 'https') {
            $stream = [Net.Security.SslStream]::new($stream, $false)
            $stream.AuthenticateAsClient($requestUri.Host)
        }
        $hostHeader = if ($requestUri.IsDefaultPort) {
            $requestUri.Host
        } else { "$($requestUri.Host):$($requestUri.Port)" }
        $wire = "GET $($requestUri.PathAndQuery) HTTP/1.1`r`n" +
            "Host: $hostHeader`r`nAuthorization: $Authorization`r`n" +
            "X-TasteGeo-Cancellation-Probe: disconnect`r`n" +
            "Connection: close`r`nAccept: application/xml`r`n`r`n"
        $bytes = [Text.Encoding]::ASCII.GetBytes($wire)
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush()
        return [pscustomobject]@{ Client = $tcp; Stream = $stream }
    } catch {
        if ($stream) { $stream.Dispose() }
        $tcp.Dispose()
        throw 'RAW_REQUEST_START_FAILED'
    }
}

function Stop-RawAuthorizedRequest([pscustomobject]$Connection) {
    if ($null -eq $Connection) { return }
    try {
        $Connection.Client.Client.LingerState = [Net.Sockets.LingerOption]::new($true, 0)
        $Connection.Client.Dispose()
    } finally { $Connection.Stream.Dispose() }
}

function Invoke-Followup([Uri]$BaseUri, [string]$Authorization) {
    $client = New-ProbeClient 15
    $request = New-AuthorizedRequest $BaseUri $Authorization
    try {
        $response = $client.Send($request, [Net.Http.HttpCompletionOption]::ResponseHeadersRead)
        try { return [int]$response.StatusCode -eq 200 } finally { $response.Dispose() }
    } catch { return $false } finally { $request.Dispose(); $client.Dispose() }
}

function Invoke-BackendCancellationProbe(
    [string]$Name,
    [Uri]$BaseUri,
    [string]$Authorization,
    [string]$PsqlPath,
    [hashtable]$PostgresEnvironment,
    [int]$TimeoutSeconds
) {
    $holder = $null
    $rawConnection = $null
    $lockWaitObserved = $false
    $disconnectCancellation = $false
    $earlyStatus = 'none'
    $earlyFailure = 'none'
    $earlyCategory = 'client-disconnect'
    $holderApplicationName = "tastegeo-diff016-lock-$PID"
    try {
        $zeroState = Wait-LockCount $PsqlPath $PostgresEnvironment $false `
            { param($count) $count -eq 0 } 5
        if (-not $zeroState) { throw "${Name}_BACKEND_LOCK_ZERO_STATE_FAILED" }
        $holder = Start-LockHolder $PsqlPath $PostgresEnvironment $holderApplicationName
        $holderReady = Wait-LockCount $PsqlPath $PostgresEnvironment $true `
            { param($count) $count -ge 1 } $TimeoutSeconds
        if (-not $holderReady) { throw "${Name}_LOCK_HOLDER_NOT_OBSERVED" }

        $rawConnection = Start-RawAuthorizedRequest $BaseUri $Authorization
        $lockWaitObserved = Wait-LockCount $PsqlPath $PostgresEnvironment $false `
            { param($count) $count -ge 1 } $TimeoutSeconds
        if (-not $lockWaitObserved) { throw "${Name}_BACKEND_LOCK_WAIT_NOT_OBSERVED" }

        Stop-RawAuthorizedRequest $rawConnection
        $rawConnection = $null
        $earlyFailure = 'cancelled'
        $disconnectCancellation = Wait-LockCount $PsqlPath $PostgresEnvironment $false `
            { param($count) $count -eq 0 } $TimeoutSeconds
    } finally {
        Stop-RawAuthorizedRequest $rawConnection
        Stop-LockHolder $holder $PsqlPath $PostgresEnvironment $holderApplicationName
    }
    $followupRecovered = Invoke-Followup $BaseUri $Authorization
    return [pscustomobject]@{
        LockWaitObserved = $lockWaitObserved
        DisconnectCancellation = $disconnectCancellation
        FollowupRecovered = $followupRecovered
        EarlyStatus = $earlyStatus
        EarlyFailure = $earlyFailure
        EarlyCategory = $earlyCategory
    }
}

function Test-CandidateBinary([string]$Path, [bool]$DigestRequired) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw 'CANDIDATE_BINARY_UNAVAILABLE'
    }
    $expected = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', 'Process')
    if ([string]::IsNullOrWhiteSpace($expected)) {
        if ($DigestRequired) { throw 'CANDIDATE_BINARY_DIGEST_REQUIRED' }
        return
    }
    $actual = 'sha256:' + (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -cne $expected) { throw 'CANDIDATE_BINARY_DIGEST_MISMATCH' }
}

function Get-CandidateFailureCategory([string]$ErrorText) {
    foreach ($entry in @(
            @('OWS bootstrap failed', 'ows-bootstrap'), @('security bootstrap failed', 'security-bootstrap'),
            @('feature lock', 'feature-lock'), @('tile cache', 'tile-cache'),
            @('address', 'listen-address'), @('required', 'required-input'),
            @('permission', 'permission'))) {
        if ($ErrorText.Contains($entry[0], [StringComparison]::OrdinalIgnoreCase)) { return $entry[1] }
    }
    return 'other'
}

function Write-ProbeResult([string]$Prefix, [pscustomobject]$Result) {
    if ($Prefix -ceq 'REFERENCE') {
        Write-Output "REFERENCE_BACKEND_LOCK_WAIT_OBSERVED=$($Result.LockWaitObserved)"
        Write-Output "REFERENCE_BACKEND_DISCONNECT_CANCELLATION=$($Result.DisconnectCancellation)"
        Write-Output "REFERENCE_BACKEND_FOLLOWUP_RECOVERED=$($Result.FollowupRecovered)"
        Write-Output "REFERENCE_BACKEND_REQUEST_EARLY_STATUS=$($Result.EarlyStatus)"
        Write-Output "REFERENCE_BACKEND_REQUEST_EARLY_FAILURE=$($Result.EarlyFailure)"
        Write-Output "REFERENCE_BACKEND_REQUEST_EARLY_CATEGORY=$($Result.EarlyCategory)"
        return
    }
    if ($Prefix -cne 'CANDIDATE') { throw 'PROBE_RESULT_PREFIX_INVALID' }
    Write-Output "CANDIDATE_BACKEND_LOCK_WAIT_OBSERVED=$($Result.LockWaitObserved)"
    Write-Output "CANDIDATE_BACKEND_DISCONNECT_CANCELLATION=$($Result.DisconnectCancellation)"
    Write-Output "CANDIDATE_BACKEND_FOLLOWUP_RECOVERED=$($Result.FollowupRecovered)"
    Write-Output "CANDIDATE_BACKEND_REQUEST_EARLY_STATUS=$($Result.EarlyStatus)"
    Write-Output "CANDIDATE_BACKEND_REQUEST_EARLY_FAILURE=$($Result.EarlyFailure)"
    Write-Output "CANDIDATE_BACKEND_REQUEST_EARLY_CATEGORY=$($Result.EarlyCategory)"
}

function Test-ProbeDecision([pscustomobject]$Reference, [pscustomobject]$Candidate) {
    return $Reference.LockWaitObserved -and $Reference.DisconnectCancellation -and
        $Reference.FollowupRecovered -and $Candidate.LockWaitObserved -and
        $Candidate.DisconnectCancellation -and $Candidate.FollowupRecovered -and
        $Reference.EarlyStatus -ceq $Candidate.EarlyStatus -and
        $Reference.EarlyFailure -ceq $Candidate.EarlyFailure -and
        $Reference.EarlyCategory -ceq $Candidate.EarlyCategory
}

function Invoke-SelfTest {
    $pass = [pscustomobject]@{
        LockWaitObserved = $true; DisconnectCancellation = $true; FollowupRecovered = $true
        EarlyStatus = 'none'; EarlyFailure = 'cancelled'; EarlyCategory = 'client-disconnect'
    }
    $fail = $pass.PSObject.Copy()
    $fail.DisconnectCancellation = $false
    $parsed = ConvertFrom-PostgisUrl 'postgresql://user:secret@example.invalid:5432/database'
    if ($parsed.PGDATABASE -cne 'database' -or $parsed.PGPORT -cne '5432' -or
        -not (Test-ProbeDecision $pass $pass) -or (Test-ProbeDecision $pass $fail)) {
        throw 'backend cancellation differential self-test failed'
    }
    Write-Output 'BACKEND_CANCELLATION_DIFFERENTIAL_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

$fileValues = Read-BoundedEnvironmentFile $EnvFile
$settings = @{}
foreach ($name in @(
        'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION', 'TASTEGEO_DIFF_READER_TOKEN',
        'GEOSERVER_DATA_DIR', 'POSTGIS_URL')) {
    $settings[$name] = Get-Setting $name $fileValues
}
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
    $CandidateBinaryPath = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
}
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) { throw 'CANDIDATE_BINARY_UNAVAILABLE' }
$candidateBinary = (Resolve-Path -LiteralPath $CandidateBinaryPath).Path
if ($RequireReleaseEvidence) {
    $head = (& git -C $root rev-parse HEAD 2>$null | Out-String).Trim()
    $status = (& git -C $root status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $head -notmatch '^[0-9a-f]{40}$' -or
        -not [string]::IsNullOrWhiteSpace($status)) {
        throw 'DIFFERENTIAL_RELEASE_EVIDENCE_REQUIRES_CLEAN_SOURCE'
    }
}
Test-CandidateBinary $candidateBinary ([bool]$RequireReleaseEvidence)

$referenceUri = [Uri](([string]$settings.REFERENCE_URL).TrimEnd('/') + '/')
if (-not $referenceUri.IsAbsoluteUri -or $referenceUri.Scheme -notin @('http', 'https') -or
    $referenceUri.UserInfo -or $referenceUri.Query -or $referenceUri.Fragment) {
    throw 'REFERENCE_URL_INVALID'
}
$psqlPath = Get-PsqlPath
$postgresEnvironment = ConvertFrom-PostgisUrl ([string]$settings.POSTGIS_URL)
$port = Get-FreePort
$candidateUri = [Uri]"http://127.0.0.1:$port/"
$temporary = Join-Path ([IO.Path]::GetTempPath()) `
    ("tastegeo-backend-cancel-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temporary | Out-Null
$process = $null
try {
    $cacheDirectory = Join-Path $temporary 'cache'
    New-Item -ItemType Directory -Path $cacheDirectory | Out-Null
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $candidateBinary
    $start.UseShellExecute = $false; $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true; $start.RedirectStandardError = $true
    foreach ($key in @($start.Environment.Keys | Where-Object {
                $_.StartsWith('GEOSERVER_RS_', [StringComparison]::OrdinalIgnoreCase) })) {
        $start.Environment.Remove($key) | Out-Null
    }
    $start.Environment['GEOSERVER_DATA_DIR'] = [string]$settings.GEOSERVER_DATA_DIR
    $start.Environment['POSTGIS_URL'] = [string]$settings.POSTGIS_URL
    $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$port"
    $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "http://127.0.0.1:$port/ows"
    $start.Environment['GEOSERVER_RS_BEARER_TOKEN'] = [string]$settings.TASTEGEO_DIFF_READER_TOKEN
    $start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $cacheDirectory
    $process = [Diagnostics.Process]::new(); $process.StartInfo = $start
    if (-not $process.Start()) { throw 'CANDIDATE_START_FAILED' }
    $process.BeginOutputReadLine()

    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $ready = $false
    do {
        if ($process.HasExited) {
            $category = Get-CandidateFailureCategory $process.StandardError.ReadToEnd()
            throw "CANDIDATE_EXITED_DURING_STARTUP=$category"
        }
        $readinessClient = New-ProbeClient 5
        try {
            $probe = $readinessClient.GetAsync([Uri]::new($candidateUri, 'health/ready')).GetAwaiter().GetResult()
            try { $ready = [int]$probe.StatusCode -eq 200 } finally { $probe.Dispose() }
        } catch { $ready = $false } finally { $readinessClient.Dispose() }
        if (-not $ready) { Start-Sleep -Milliseconds 200 }
    } while (-not $ready -and [DateTime]::UtcNow -lt $deadline)
    if (-not $ready) { throw 'CANDIDATE_READINESS_TIMEOUT' }

    $reference = Invoke-BackendCancellationProbe 'REFERENCE' $referenceUri `
        ([string]$settings.REFERENCE_READER_AUTHORIZATION) $psqlPath $postgresEnvironment `
        $ObservationTimeoutSeconds
    $candidate = Invoke-BackendCancellationProbe 'CANDIDATE' $candidateUri `
        ("Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)") $psqlPath `
        $postgresEnvironment $ObservationTimeoutSeconds
    Write-ProbeResult 'REFERENCE' $reference
    Write-ProbeResult 'CANDIDATE' $candidate
    Write-Output 'BACKEND_CANCELLATION_DIFFERENTIAL_REQUESTS=4'
    if (-not (Test-ProbeDecision $reference $candidate)) {
        Write-Output 'BACKEND_CANCELLATION_DIFFERENTIAL_GATE=FAIL'
        exit 5
    }
    Write-Output 'BACKEND_CANCELLATION_DIFFERENTIAL_GATE=PASS'
} finally {
    if ($process) {
        if (-not $process.HasExited) { $process.Kill($true); $process.WaitForExit(15000) | Out-Null }
        $process.Dispose()
    }
    if (Test-Path -LiteralPath $temporary) { [IO.Directory]::Delete($temporary, $true) }
}

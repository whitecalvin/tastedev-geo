$script:DifferentialRunnerRoot = Split-Path -Parent $PSScriptRoot
$script:DifferentialMaximumEnvironmentBytes = 1MB
$script:DifferentialMaximumResponseBytes = 8MB

function Read-DifferentialEnvironmentFile([string]$Path) {
    $values = @{}
    if ([string]::IsNullOrWhiteSpace($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $values }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or $item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or $item.Length -gt $script:DifferentialMaximumEnvironmentBytes) {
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

function Get-DifferentialSetting([string]$Name, [hashtable]$FileValues) {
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

function Get-DifferentialSettings([string]$EnvFile, [string[]]$Names) {
    $fileValues = Read-DifferentialEnvironmentFile $EnvFile
    $settings = @{}
    foreach ($name in $Names) {
        $settings[$name] = Get-DifferentialSetting $name $fileValues
    }
    return $settings
}

function Get-DifferentialReferenceUri([string]$Value) {
    $uri = [Uri]($Value.TrimEnd('/') + '/')
    if (-not $uri.IsAbsoluteUri -or $uri.Scheme -notin @('http', 'https') -or
        $uri.UserInfo -or $uri.Query -or $uri.Fragment) {
        throw 'REFERENCE_URL_INVALID'
    }
    return $uri
}

function Get-DifferentialFreePort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    try { return ([Net.IPEndPoint]$listener.LocalEndpoint).Port } finally { $listener.Stop() }
}

function Assert-DifferentialReleaseBinding(
    [string]$CandidateBinaryPath,
    [bool]$RequireReleaseEvidence
) {
    if (-not (Test-Path -LiteralPath $CandidateBinaryPath -PathType Leaf)) {
        throw 'CANDIDATE_BINARY_UNAVAILABLE'
    }
    if ($RequireReleaseEvidence) {
        $head = (& git -C $script:DifferentialRunnerRoot rev-parse HEAD 2>$null | Out-String).Trim()
        $status = (& git -C $script:DifferentialRunnerRoot status --porcelain=v1 `
                --untracked-files=all 2>$null | Out-String).Trim()
        if ($LASTEXITCODE -ne 0 -or $head -notmatch '^[0-9a-f]{40}$' -or
            -not [string]::IsNullOrWhiteSpace($status)) {
            throw 'DIFFERENTIAL_RELEASE_EVIDENCE_REQUIRES_CLEAN_SOURCE'
        }
    }
    $expected = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', 'Process')
    if ([string]::IsNullOrWhiteSpace($expected)) {
        if ($RequireReleaseEvidence) { throw 'CANDIDATE_BINARY_DIGEST_REQUIRED' }
        return
    }
    if ($expected -notmatch '^sha256:[0-9a-f]{64}$') {
        throw 'CANDIDATE_BINARY_DIGEST_INVALID'
    }
    $actual = 'sha256:' + (Get-FileHash -LiteralPath $CandidateBinaryPath `
            -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -cne $expected) { throw 'CANDIDATE_BINARY_DIGEST_MISMATCH' }
}

function Get-DifferentialCandidateFailureCategory([string]$ErrorText) {
    foreach ($entry in @(
            @('OWS bootstrap failed', 'ows-bootstrap'),
            @('security bootstrap failed', 'security-bootstrap'),
            @('feature lock', 'feature-lock'), @('tile cache', 'tile-cache'),
            @('address', 'listen-address'), @('required', 'required-input'),
            @('permission', 'permission'))) {
        if ($ErrorText.Contains($entry[0], [StringComparison]::OrdinalIgnoreCase)) {
            return $entry[1]
        }
    }
    return 'other'
}

function Start-DifferentialCandidate(
    [string]$CandidateBinaryPath,
    [hashtable]$Settings,
    [int]$StartupTimeoutSeconds = 45
) {
    $port = Get-DifferentialFreePort
    $uri = [Uri]"http://127.0.0.1:$port/"
    $temporary = Join-Path ([IO.Path]::GetTempPath()) `
        ("tastegeo-differential-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $temporary | Out-Null
    $process = $null
    try {
        $cacheDirectory = Join-Path $temporary 'cache'
        New-Item -ItemType Directory -Path $cacheDirectory | Out-Null
        $start = [Diagnostics.ProcessStartInfo]::new()
        $start.FileName = $CandidateBinaryPath
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        foreach ($key in @($start.Environment.Keys | Where-Object {
                    $_.StartsWith('GEOSERVER_RS_', [StringComparison]::OrdinalIgnoreCase) })) {
            $start.Environment.Remove($key) | Out-Null
        }
        $start.Environment['GEOSERVER_DATA_DIR'] = [string]$Settings.GEOSERVER_DATA_DIR
        $start.Environment['POSTGIS_URL'] = [string]$Settings.POSTGIS_URL
        $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$port"
        $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "http://127.0.0.1:$port/ows"
        $start.Environment['GEOSERVER_RS_BEARER_TOKEN'] = `
            [string]$Settings.TASTEGEO_DIFF_READER_TOKEN
        $start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $cacheDirectory
        $process = [Diagnostics.Process]::new()
        $process.StartInfo = $start
        if (-not $process.Start()) { throw 'CANDIDATE_START_FAILED' }
        $process.BeginOutputReadLine()

        $handler = [Net.Http.SocketsHttpHandler]::new()
        $handler.AllowAutoRedirect = $false
        $handler.ConnectTimeout = [TimeSpan]::FromSeconds(3)
        $client = [Net.Http.HttpClient]::new($handler, $true)
        $client.Timeout = [TimeSpan]::FromSeconds(5)
        try {
            $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
            $ready = $false
            do {
                if ($process.HasExited) {
                    $category = Get-DifferentialCandidateFailureCategory `
                        $process.StandardError.ReadToEnd()
                    throw "CANDIDATE_EXITED_DURING_STARTUP=$category"
                }
                try {
                    $probe = $client.GetAsync([Uri]::new($uri, 'health/ready')).GetAwaiter().GetResult()
                    try { $ready = [int]$probe.StatusCode -eq 200 } finally { $probe.Dispose() }
                } catch { $ready = $false }
                if (-not $ready) { Start-Sleep -Milliseconds 200 }
            } while (-not $ready -and [DateTime]::UtcNow -lt $deadline)
            if (-not $ready) { throw 'CANDIDATE_READINESS_TIMEOUT' }
        } finally { $client.Dispose() }
        return [pscustomobject]@{ Process = $process; Uri = $uri; Temporary = $temporary }
    } catch {
        if ($process) {
            if (-not $process.HasExited) { $process.Kill($true); $process.WaitForExit(10000) | Out-Null }
            $process.Dispose()
        }
        if (Test-Path -LiteralPath $temporary) { [IO.Directory]::Delete($temporary, $true) }
        throw
    }
}

function Stop-DifferentialCandidate([pscustomobject]$Candidate) {
    if ($null -eq $Candidate) { return }
    if ($Candidate.Process) {
        if (-not $Candidate.Process.HasExited) {
            $Candidate.Process.Kill($true)
            $Candidate.Process.WaitForExit(15000) | Out-Null
        }
        $Candidate.Process.Dispose()
    }
    if (Test-Path -LiteralPath $Candidate.Temporary) {
        [IO.Directory]::Delete($Candidate.Temporary, $true)
    }
}

function New-DifferentialHttpClient([int]$TimeoutSeconds = 30) {
    $handler = [Net.Http.SocketsHttpHandler]::new()
    $handler.AllowAutoRedirect = $false
    $handler.ConnectTimeout = [TimeSpan]::FromSeconds(5)
    $client = [Net.Http.HttpClient]::new($handler, $true)
    $client.Timeout = [TimeSpan]::FromSeconds($TimeoutSeconds)
    return $client
}

function Read-DifferentialBoundedBody([Net.Http.HttpContent]$Content) {
    $stream = $Content.ReadAsStream()
    try {
        $memory = [IO.MemoryStream]::new()
        try {
            $buffer = [byte[]]::new(16384)
            while (($read = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                if ($memory.Length + $read -gt $script:DifferentialMaximumResponseBytes) {
                    throw 'DIFFERENTIAL_RESPONSE_LIMIT_EXCEEDED'
                }
                $memory.Write($buffer, 0, $read)
            }
            return $memory.ToArray()
        } finally { $memory.Dispose() }
    } finally { $stream.Dispose() }
}

function Invoke-DifferentialRequest(
    [Net.Http.HttpClient]$Client,
    [Uri]$BaseUri,
    [string]$PathAndQuery,
    [string]$Authorization
) {
    $request = [Net.Http.HttpRequestMessage]::new(
        [Net.Http.HttpMethod]::Get, [Uri]::new($BaseUri, $PathAndQuery))
    try {
        if (-not $request.Headers.TryAddWithoutValidation('Authorization', $Authorization)) {
            throw 'AUTHORIZATION_HEADER_INVALID'
        }
        $response = $Client.Send(
            $request, [Net.Http.HttpCompletionOption]::ResponseHeadersRead)
        try {
            $mediaType = if ($response.Content.Headers.ContentType) {
                [string]$response.Content.Headers.ContentType.MediaType
            } else {
                $rawContentTypes = $null
                if ($response.Content.Headers.TryGetValues('Content-Type', [ref]$rawContentTypes)) {
                    ([string]@($rawContentTypes)[0]).Split(';')[0].Trim().ToLowerInvariant()
                } else { 'none' }
            }
            return [pscustomobject]@{
                Status = [int]$response.StatusCode
                MediaType = $mediaType
                Body = Read-DifferentialBoundedBody $response.Content
            }
        } finally { $response.Dispose() }
    } catch [OperationCanceledException] { throw 'DIFFERENTIAL_REQUEST_TIMEOUT' }
    catch { throw 'DIFFERENTIAL_REQUEST_FAILED' }
    finally { $request.Dispose() }
}

function ConvertTo-DifferentialQuery([hashtable]$Query) {
    return (($Query.Keys | Sort-Object | ForEach-Object {
                '{0}={1}' -f [Uri]::EscapeDataString([string]$_),
                [Uri]::EscapeDataString([string]$Query[$_])
            }) -join '&')
}

function Invoke-DifferentialSemanticComparison(
    [ValidateSet('xml', 'geojson', 'json', 'ogc-exception')][string]$Kind,
    [byte[]]$ReferenceBody,
    [byte[]]$CandidateBody,
    [string]$TemporaryDirectory
) {
    $referencePath = Join-Path $TemporaryDirectory `
        ("reference-{0}.body" -f [guid]::NewGuid().ToString('N'))
    $candidatePath = Join-Path $TemporaryDirectory `
        ("candidate-{0}.body" -f [guid]::NewGuid().ToString('N'))
    try {
        [IO.File]::WriteAllBytes($referencePath, $ReferenceBody)
        [IO.File]::WriteAllBytes($candidatePath, $CandidateBody)
        $executable = Join-Path $script:DifferentialRunnerRoot 'target\debug\compat-tests.exe'
        if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
            & cargo build --locked --quiet -p compat-tests --bin compat-tests
            if ($LASTEXITCODE -ne 0) { throw 'DIFFERENTIAL_COMPARATOR_BUILD_FAILED' }
        }
        & $executable --kind $Kind --reference $referencePath --candidate $candidatePath `
            *> $null
        return $LASTEXITCODE -eq 0
    } finally {
        if (Test-Path -LiteralPath $referencePath) { [IO.File]::Delete($referencePath) }
        if (Test-Path -LiteralPath $candidatePath) { [IO.File]::Delete($candidatePath) }
    }
}

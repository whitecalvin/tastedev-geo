param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [string]$CandidateBinaryPath,
    [ValidateRange(5, 120)][int]$StartupTimeoutSeconds = 45,
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$maximumEnvironmentBytes = 1MB
$maximumResponseBytes = 8MB
$featureTypes = @('tastegeo_diff:postgis_fixture')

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

function Get-FreePort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    try { return ([Net.IPEndPoint]$listener.LocalEndpoint).Port } finally { $listener.Stop() }
}

function Read-BoundedBody([Net.Http.HttpContent]$Content) {
    $stream = $Content.ReadAsStream()
    try {
        $memory = [IO.MemoryStream]::new()
        try {
            $buffer = [byte[]]::new(16384)
            while (($read = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                if ($memory.Length + $read -gt $maximumResponseBytes) {
                    throw 'POSTGIS_RESPONSE_LIMIT_EXCEEDED'
                }
                $memory.Write($buffer, 0, $read)
            }
            return $memory.ToArray()
        } finally { $memory.Dispose() }
    } finally { $stream.Dispose() }
}

function Invoke-BoundedRequest(
    [Net.Http.HttpClient]$Client,
    [Uri]$BaseUri,
    [string]$Path,
    [string]$Authorization
) {
    $request = [Net.Http.HttpRequestMessage]::new(
        [Net.Http.HttpMethod]::Get, [Uri]::new($BaseUri, $Path))
    try {
        if (-not $request.Headers.TryAddWithoutValidation('Authorization', $Authorization)) {
            throw 'AUTHORIZATION_HEADER_INVALID'
        }
        $response = $Client.Send(
            $request, [Net.Http.HttpCompletionOption]::ResponseHeadersRead)
        try {
            [pscustomobject]@{
                Status = [int]$response.StatusCode
                MediaType = if ($response.Content.Headers.ContentType) {
                    [string]$response.Content.Headers.ContentType.MediaType
                } else { 'none' }
                Body = Read-BoundedBody $response.Content
            }
        } finally { $response.Dispose() }
    } finally { $request.Dispose() }
}

function Get-MatchedCount([byte[]]$Body) {
    if ($Body.Length -eq 0) { return 'unknown' }
    $text = [Text.Encoding]::UTF8.GetString($Body)
    foreach ($attribute in @('numberMatched', 'numberOfFeatures')) {
        $match = [regex]::Match(
            $text, ('\b' + $attribute + '\s*=\s*["''](unknown|[0-9]{1,20})["'']'),
            [Text.RegularExpressions.RegexOptions]::IgnoreCase)
        if ($match.Success) { return $match.Groups[1].Value.ToLowerInvariant() }
    }
    return 'unknown'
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
            @('OWS bootstrap failed', 'ows-bootstrap'),
            @('security bootstrap failed', 'security-bootstrap'),
            @('feature lock', 'feature-lock'),
            @('tile cache', 'tile-cache'),
            @('address', 'listen-address'),
            @('required', 'required-input'),
            @('permission', 'permission'))) {
        if ($ErrorText.Contains($entry[0], [StringComparison]::OrdinalIgnoreCase)) {
            return $entry[1]
        }
    }
    return 'other'
}

function Invoke-SelfTest {
    $wfs20 = [Text.Encoding]::UTF8.GetBytes(
        '<wfs:FeatureCollection xmlns:wfs="http://www.opengis.net/wfs/2.0" numberMatched="7" numberReturned="0"/>')
    $wfs10 = [Text.Encoding]::UTF8.GetBytes(
        '<wfs:FeatureCollection xmlns:wfs="http://www.opengis.net/wfs" numberOfFeatures="4"/>')
    $missing = [Text.Encoding]::UTF8.GetBytes('<wfs:FeatureCollection/>')
    if ((Get-MatchedCount $wfs20) -cne '7' -or
        (Get-MatchedCount $wfs10) -cne '4' -or
        (Get-MatchedCount $missing) -cne 'unknown' -or
        $featureTypes.Count -ne 1) {
        throw 'PostGIS reference differential parser self-test failed'
    }
    Write-Output 'POSTGIS_REFERENCE_DIFFERENTIAL_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

$fileValues = Read-BoundedEnvironmentFile $EnvFile
$required = @(
    'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION', 'TASTEGEO_DIFF_READER_TOKEN',
    'GEOSERVER_DATA_DIR', 'POSTGIS_URL'
)
$settings = @{}
foreach ($name in $required) { $settings[$name] = Get-Setting $name $fileValues }

if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
    $CandidateBinaryPath = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
}
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
    throw 'CANDIDATE_BINARY_UNAVAILABLE'
}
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

$port = Get-FreePort
$candidateUri = [Uri]"http://127.0.0.1:$port/"
$temporary = Join-Path ([IO.Path]::GetTempPath()) `
    ("tastegeo-postgis-diff-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temporary | Out-Null
$process = $null
$handler = $null
$client = $null
try {
    $cacheDirectory = Join-Path $temporary 'cache'
    New-Item -ItemType Directory -Path $cacheDirectory | Out-Null
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $candidateBinary
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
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
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $start
    if (-not $process.Start()) { throw 'CANDIDATE_START_FAILED' }
    $process.BeginOutputReadLine()

    $handler = [Net.Http.SocketsHttpHandler]::new()
    $handler.AllowAutoRedirect = $false
    $handler.ConnectTimeout = [TimeSpan]::FromSeconds(5)
    $client = [Net.Http.HttpClient]::new($handler)
    $client.Timeout = [TimeSpan]::FromSeconds(15)
    $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
    $ready = $false
    do {
        if ($process.HasExited) {
            $category = Get-CandidateFailureCategory $process.StandardError.ReadToEnd()
            throw "CANDIDATE_EXITED_DURING_STARTUP=$category"
        }
        try {
            $probe = $client.GetAsync([Uri]::new($candidateUri, 'health/ready')).GetAwaiter().GetResult()
            try { $ready = [int]$probe.StatusCode -eq 200 } finally { $probe.Dispose() }
        } catch { $ready = $false }
        if (-not $ready) { Start-Sleep -Milliseconds 200 }
    } while (-not $ready -and [DateTime]::UtcNow -lt $deadline)
    if (-not $ready) { throw 'CANDIDATE_READINESS_TIMEOUT' }

    $statusExactCount = 0
    $contentExactCount = 0
    $matchedExactCount = 0
    for ($index = 0; $index -lt $featureTypes.Count; $index++) {
        $encodedType = [Uri]::EscapeDataString($featureTypes[$index])
        $path = "wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=$encodedType&RESULTTYPE=hits"
        $reference = Invoke-BoundedRequest $client $referenceUri $path `
            ([string]$settings.REFERENCE_READER_AUTHORIZATION)
        $candidate = Invoke-BoundedRequest $client $candidateUri $path `
            ("Bearer $([string]$settings.TASTEGEO_DIFF_READER_TOKEN)")
        $referenceMatched = Get-MatchedCount $reference.Body
        $candidateMatched = Get-MatchedCount $candidate.Body
        $statusExact = $reference.Status -eq $candidate.Status
        $contentExact = $reference.MediaType -ceq $candidate.MediaType
        $matchedExact = $referenceMatched -cne 'unknown' -and
            $referenceMatched -ceq $candidateMatched
        if ($statusExact) { $statusExactCount++ }
        if ($contentExact) { $contentExactCount++ }
        if ($matchedExact) { $matchedExactCount++ }
        $recordIndex = ($index + 1).ToString('000')
        Write-Output ("POSTGIS_REFERENCE_RESULT INDEX=$recordIndex " +
            "STATUS_EXACT=$($statusExact.ToString().ToLowerInvariant()) " +
            "CONTENT_TYPE_EXACT=$($contentExact.ToString().ToLowerInvariant()) " +
            "MATCHED_EXACT=$($matchedExact.ToString().ToLowerInvariant()) " +
            "REFERENCE_STATUS=$($reference.Status) CANDIDATE_STATUS=$($candidate.Status) " +
            "REFERENCE_MEDIA=$($reference.MediaType) CANDIDATE_MEDIA=$($candidate.MediaType) " +
            "REFERENCE_MATCHED=$referenceMatched CANDIDATE_MATCHED=$candidateMatched")
    }
    Write-Output "POSTGIS_REFERENCE_FEATURE_TYPE_COUNT=$($featureTypes.Count)"
    Write-Output "POSTGIS_REFERENCE_STATUS_EXACT=$statusExactCount"
    Write-Output "POSTGIS_REFERENCE_CONTENT_TYPE_EXACT=$contentExactCount"
    Write-Output "POSTGIS_REFERENCE_MATCHED_EXACT=$matchedExactCount"
    if ($statusExactCount -ne $featureTypes.Count -or
        $contentExactCount -ne $featureTypes.Count -or
        $matchedExactCount -ne $featureTypes.Count) {
        Write-Output 'POSTGIS_REFERENCE_DIFFERENTIAL_GATE=FAIL'
        exit 5
    }
    Write-Output 'POSTGIS_REFERENCE_DIFFERENTIAL_GATE=PASS'
} finally {
    if ($client) { $client.Dispose() }
    if ($handler) { $handler.Dispose() }
    if ($process) {
        if (-not $process.HasExited) { $process.Kill($true); $process.WaitForExit(15000) | Out-Null }
        $process.Dispose()
    }
    if (Test-Path -LiteralPath $temporary) { [IO.Directory]::Delete($temporary, $true) }
}

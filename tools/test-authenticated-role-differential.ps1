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

function Get-CaseContracts {
    @(
        [pscustomobject]@{ Id='auth-reader-wms-capabilities'; Identity='reader'; Path='wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0'; Structural=$true }
        [pscustomobject]@{ Id='auth-reader-wfs-capabilities'; Identity='reader'; Path='wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0'; Structural=$true }
        [pscustomobject]@{ Id='auth-reader-wmts-capabilities'; Identity='reader'; Path='gwc/service/wmts?SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0'; Structural=$true }
        [pscustomobject]@{ Id='auth-reader-wcs-capabilities'; Identity='reader'; Path='wcs?SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.1'; Structural=$true }
        [pscustomobject]@{ Id='auth-reader-rest-workspaces'; Identity='reader'; Path='rest/workspaces.json'; Structural=$false }
        [pscustomobject]@{ Id='auth-admin-wms-capabilities'; Identity='administrator'; Path='wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0'; Structural=$true }
        [pscustomobject]@{ Id='auth-admin-wfs-capabilities'; Identity='administrator'; Path='wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0'; Structural=$true }
        [pscustomobject]@{ Id='auth-admin-wmts-capabilities'; Identity='administrator'; Path='gwc/service/wmts?SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0'; Structural=$true }
        [pscustomobject]@{ Id='auth-admin-wcs-capabilities'; Identity='administrator'; Path='wcs?SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.1'; Structural=$true }
        [pscustomobject]@{ Id='auth-admin-rest-workspaces'; Identity='administrator'; Path='rest/workspaces.json'; Structural=$false }
    )
}

function Read-BoundedEnvironmentFile([string]$Path) {
    $values = @{}
    if ([string]::IsNullOrWhiteSpace($Path) -or -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $values
    }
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
                    throw 'DIFFERENTIAL_RESPONSE_LIMIT_EXCEEDED'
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

function Test-BinaryDigest([string]$Path, [bool]$Required) {
    $expected = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY_SHA256', 'Process')
    if ([string]::IsNullOrWhiteSpace($expected)) {
        if ($Required) { throw 'CANDIDATE_BINARY_DIGEST_REQUIRED' }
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
    $cases = @(Get-CaseContracts)
    if ($cases.Count -ne 10 -or @($cases | Where-Object Structural).Count -ne 8 -or
        @($cases | Where-Object Identity -eq 'reader').Count -ne 5 -or
        @($cases | Where-Object Identity -eq 'administrator').Count -ne 5 -or
        @($cases.Id | Sort-Object -Unique).Count -ne 10) {
        throw 'authenticated role case contract is invalid'
    }
    Write-Output 'AUTHENTICATED_ROLE_DIFFERENTIAL_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }

$fileValues = Read-BoundedEnvironmentFile $EnvFile
$required = @(
    'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION', 'REFERENCE_ADMIN_AUTHORIZATION',
    'TASTEGEO_DIFF_READER_TOKEN', 'TASTEGEO_DIFF_ADMIN_TOKEN',
    'GEOSERVER_DATA_DIR', 'POSTGIS_URL'
)
$settings = @{}
foreach ($name in $required) { $settings[$name] = Get-Setting $name $fileValues }
if ($settings.REFERENCE_READER_AUTHORIZATION -ceq $settings.REFERENCE_ADMIN_AUTHORIZATION -or
    $settings.TASTEGEO_DIFF_READER_TOKEN -ceq $settings.TASTEGEO_DIFF_ADMIN_TOKEN) {
    throw 'AUTHENTICATED_ROLE_IDENTITIES_NOT_DISTINCT'
}

if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath)) {
    $CandidateBinaryPath = [Environment]::GetEnvironmentVariable(
        'TASTEGEO_DIFF_CANDIDATE_BINARY', 'Process')
}
if ([string]::IsNullOrWhiteSpace($CandidateBinaryPath) -or
    -not (Test-Path -LiteralPath $CandidateBinaryPath -PathType Leaf)) {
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
Test-BinaryDigest $candidateBinary ([bool]$RequireReleaseEvidence)

$referenceText = ([string]$settings.REFERENCE_URL).TrimEnd('/') + '/'
$referenceUri = [Uri]$referenceText
if (-not $referenceUri.IsAbsoluteUri -or $referenceUri.Scheme -notin @('http', 'https') -or
    $referenceUri.UserInfo -or $referenceUri.Query -or $referenceUri.Fragment) {
    throw 'REFERENCE_URL_INVALID'
}

$port = Get-FreePort
$candidateUri = [Uri]"http://127.0.0.1:$port/"
$temporary = Join-Path ([IO.Path]::GetTempPath()) `
    ("tastegeo-auth-role-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temporary | Out-Null
$process = $null
$handler = $null
$client = $null
try {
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
    $start.Environment['GEOSERVER_RS_ADMIN_BEARER_TOKEN'] = [string]$settings.TASTEGEO_DIFF_ADMIN_TOKEN
    $cacheDirectory = Join-Path $temporary 'cache'
    New-Item -ItemType Directory -Path $cacheDirectory | Out-Null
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
            $failureCategory = Get-CandidateFailureCategory $process.StandardError.ReadToEnd()
            throw "CANDIDATE_EXITED_DURING_STARTUP=$failureCategory"
        }
        try {
            $probe = $client.GetAsync([Uri]::new($candidateUri, 'health/ready')).GetAwaiter().GetResult()
            try { $ready = [int]$probe.StatusCode -eq 200 } finally { $probe.Dispose() }
        } catch { $ready = $false }
        if (-not $ready) { Start-Sleep -Milliseconds 200 }
    } while (-not $ready -and [DateTime]::UtcNow -lt $deadline)
    if (-not $ready) { throw 'CANDIDATE_READINESS_TIMEOUT' }

    $compatBinaryName = if ($IsWindows) {
        'tastegeo-compat-tests.exe'
    } else {
        'tastegeo-compat-tests'
    }
    $compat = Join-Path $root "target\debug\$compatBinaryName"
    if (-not (Test-Path -LiteralPath $compat -PathType Leaf)) {
        throw 'COMPATIBILITY_COMPARATOR_UNAVAILABLE'
    }
    $passed = 0
    foreach ($case in Get-CaseContracts) {
        $referenceAuthorization = if ($case.Identity -eq 'reader') {
            [string]$settings.REFERENCE_READER_AUTHORIZATION
        } else { [string]$settings.REFERENCE_ADMIN_AUTHORIZATION }
        $candidateToken = if ($case.Identity -eq 'reader') {
            [string]$settings.TASTEGEO_DIFF_READER_TOKEN
        } else { [string]$settings.TASTEGEO_DIFF_ADMIN_TOKEN }
        $reference = Invoke-BoundedRequest $client $referenceUri $case.Path $referenceAuthorization
        $candidate = Invoke-BoundedRequest $client $candidateUri $case.Path ("Bearer $candidateToken")
        if ($reference.Status -ne $candidate.Status -or
            $reference.MediaType -cne $candidate.MediaType) {
            Write-Output "AUTHENTICATED_ROLE_MISMATCH ID=$($case.Id) REFERENCE_STATUS=$($reference.Status) CANDIDATE_STATUS=$($candidate.Status) REFERENCE_MEDIA=$($reference.MediaType) CANDIDATE_MEDIA=$($candidate.MediaType)"
            throw "AUTHENTICATED_ROLE_CASE_MISMATCH=$($case.Id)"
        }
        if ($case.Structural) {
            $referenceFile = Join-Path $temporary ("$($case.Id)-reference.xml")
            $candidateFile = Join-Path $temporary ("$($case.Id)-candidate.xml")
            [IO.File]::WriteAllBytes($referenceFile, $reference.Body)
            [IO.File]::WriteAllBytes($candidateFile, $candidate.Body)
            $comparison = (& $compat --kind capabilities --reference $referenceFile `
                    --candidate $candidateFile 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0) {
                throw "AUTHENTICATED_ROLE_STRUCTURE_MISMATCH=$($case.Id)"
            }
        }
        $passed++
        Write-Output "AUTHENTICATED_ROLE_CASE ID=$($case.Id) PASS"
    }
    if ($passed -ne 10) { throw 'AUTHENTICATED_ROLE_CARDINALITY_MISMATCH' }
    Write-Output 'AUTHENTICATED_ROLE_DIFFERENTIAL_CASES=10'
    Write-Output 'AUTHENTICATED_ROLE_DIFFERENTIAL_STRUCTURAL=8'
    Write-Output 'AUTHENTICATED_ROLE_DIFFERENTIAL_GATE=PASS'
} finally {
    if ($client) { $client.Dispose() }
    if ($handler) { $handler.Dispose() }
    if ($process) {
        if (-not $process.HasExited) { $process.Kill($true); $process.WaitForExit(15000) | Out-Null }
        $process.Dispose()
    }
    if (Test-Path -LiteralPath $temporary) { [IO.Directory]::Delete($temporary, $true) }
}

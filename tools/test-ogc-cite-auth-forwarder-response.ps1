param(
    [switch]$MockUpstream,
    [int]$MockPort,
    [int]$MockBodyLength = 262488
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Get-FreeLoopbackPort {
    $probe = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    try {
        $probe.Start()
        ([Net.IPEndPoint]$probe.LocalEndpoint).Port
    } finally {
        $probe.Stop()
    }
}

function Wait-ProcessMarker(
    [Diagnostics.Process]$Process,
    [string]$Marker,
    [TimeSpan]$Timeout
) {
    $read = $Process.StandardOutput.ReadLineAsync()
    if (-not $read.Wait($Timeout)) {
        throw "response fixture timed out before marker: $Marker"
    }
    if ($read.Result -cne $Marker) {
        throw "response fixture did not emit expected marker: $Marker"
    }
}

function Start-PwshProcess([string[]]$Arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = (Get-Command pwsh -ErrorAction Stop).Source
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in $Arguments) {
        [void]$start.ArgumentList.Add($argument)
    }
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $start
    if (-not $process.Start()) {
        throw 'response fixture process did not start'
    }
    $process
}

if ($MockUpstream) {
    if ($MockPort -lt 1024 -or $MockBodyLength -lt 1) {
        throw 'mock upstream parameters are invalid'
    }
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, $MockPort)
    $listener.Start()
    [Console]::Out.WriteLine('MOCK_UPSTREAM_READY=PASS')
    [Console]::Out.Flush()
    try {
        $client = $listener.AcceptTcpClient()
        $stream = $client.GetStream()
        $requestBytes = [Collections.Generic.List[byte]]::new()
        while ($requestBytes.Count -lt 65536) {
            $value = $stream.ReadByte()
            if ($value -lt 0) { break }
            $requestBytes.Add([byte]$value)
            $count = $requestBytes.Count
            if ($count -ge 4 -and
                $requestBytes[$count - 4] -eq 13 -and
                $requestBytes[$count - 3] -eq 10 -and
                $requestBytes[$count - 2] -eq 13 -and
                $requestBytes[$count - 1] -eq 10) {
                break
            }
        }
        $body = [byte[]]::new($MockBodyLength)
        for ($index = 0; $index -lt $body.Length; $index++) {
            $body[$index] = [byte]($index % 251)
        }
        $header = [Text.Encoding]::ASCII.GetBytes(
            "HTTP/1.1 200 OK`r`nContent-Type: image/png`r`nContent-Length: $($body.Length)`r`nConnection: close`r`n`r`n")
        $stream.Write($header, 0, $header.Length)
        $stream.Write($body, 0, $body.Length)
        $stream.Flush()
        $stream.Dispose()
        $client.Dispose()
        [Array]::Clear($body, 0, $body.Length)
    } finally {
        $listener.Stop()
    }
    exit 0
}

$forwarder = Join-Path $PSScriptRoot 'invoke-ogc-cite-auth-forwarder.ps1'
$source = Get-Content -LiteralPath $forwarder -Raw

if ($source -match "'Content-Length'\)\)") {
    throw 'Content-Length must not be classified as a hop-by-hop header'
}
foreach ($required in @(
        '[long]$MaximumResponseBytes',
        '$context.Response.ContentLength64 = $contentLength',
        '$context.Response.SendChunked = $true',
        'OGC CITE forwarded response exceeds the body limit',
        'OGC_CITE_AUTH_FORWARDER_RESPONSE_SELF_TEST=PASS')) {
    if (-not $source.Contains($required)) {
        throw "authenticated forwarder response contract is missing: $required"
    }
}

& pwsh -NoProfile -File $forwarder -ListenPort 18080 `
    -UpstreamBase 'http://127.0.0.1:18081' -SelfTest
if ($LASTEXITCODE -ne 0) {
    throw 'authenticated forwarder response self-test failed'
}

$bodyLength = 262488
$expected = [byte[]]::new($bodyLength)
for ($index = 0; $index -lt $expected.Length; $index++) {
    $expected[$index] = [byte]($index % 251)
}
$upstreamPort = Get-FreeLoopbackPort
$forwarderPort = Get-FreeLoopbackPort
while ($forwarderPort -eq $upstreamPort) {
    $forwarderPort = Get-FreeLoopbackPort
}

$mockProcess = $null
$forwarderProcess = $null
$http = $null
try {
    $mockProcess = Start-PwshProcess @(
        '-NoProfile', '-File', $PSCommandPath, '-MockUpstream',
        '-MockPort', [string]$upstreamPort, '-MockBodyLength', [string]$bodyLength)
    Wait-ProcessMarker $mockProcess 'MOCK_UPSTREAM_READY=PASS' ([TimeSpan]::FromSeconds(10))

    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = (Get-Command pwsh -ErrorAction Stop).Source
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['TASTEGEO_CITE_FORWARD_AUTHORIZATION'] =
        'Bearer response-self-test-reader'
    $start.Environment['TASTEGEO_CITE_FORWARD_ADMIN_AUTHORIZATION'] =
        'Bearer response-self-test-admin'
    foreach ($argument in @(
            '-NoProfile', '-File', $forwarder,
            '-ListenPort', [string]$forwarderPort,
            '-UpstreamBase', "http://127.0.0.1:$upstreamPort",
            '-MaximumResponseBytes', '1MB')) {
        [void]$start.ArgumentList.Add($argument)
    }
    $forwarderProcess = [Diagnostics.Process]::new()
    $forwarderProcess.StartInfo = $start
    if (-not $forwarderProcess.Start()) {
        throw 'authenticated forwarder loopback process did not start'
    }
    Wait-ProcessMarker $forwarderProcess 'OGC_CITE_AUTH_FORWARDER_READY=PASS' `
        ([TimeSpan]::FromSeconds(10))

    $http = [Net.Http.HttpClient]::new()
    $http.Timeout = [TimeSpan]::FromSeconds(10)
    $requestTask = $http.GetAsync(
        "http://127.0.0.1:$forwarderPort/ows?SERVICE=WMTS")
    $response = $requestTask.GetAwaiter().GetResult()
    try {
        if ([int]$response.StatusCode -ne 200) {
            throw 'authenticated forwarder loopback response status mismatch'
        }
        if ($response.Content.Headers.ContentLength -ne $bodyLength) {
            throw 'authenticated forwarder loopback Content-Length mismatch'
        }
        $actual = $response.Content.ReadAsByteArrayAsync().GetAwaiter().GetResult()
        if ($actual.Length -ne $expected.Length -or
            -not [Linq.Enumerable]::SequenceEqual[byte]($expected, $actual)) {
            throw 'authenticated forwarder loopback response body mismatch'
        }
        [Array]::Clear($actual, 0, $actual.Length)
    } finally {
        $response.Dispose()
    }
} finally {
    if ($null -ne $http) { $http.Dispose() }
    foreach ($process in @($forwarderProcess, $mockProcess)) {
        if ($null -ne $process) {
            if (-not $process.HasExited) { $process.Kill($true) }
            $process.WaitForExit()
            $process.Dispose()
        }
    }
    [Array]::Clear($expected, 0, $expected.Length)
}

Write-Output 'OGC_CITE_AUTH_FORWARDER_RESPONSE_CONTRACT=PASS'
Write-Output 'OGC_CITE_AUTH_FORWARDER_LOOPBACK_RESPONSE=PASS'

param(
    [ValidateRange(1024, 65535)] [int]$ListenPort,
    [string]$UpstreamBase,
    [ValidateRange(1MB, 256MB)] [long]$MaximumRequestBytes = 64MB,
    [ValidateRange(1MB, 256MB)] [long]$MaximumResponseBytes = 64MB,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$hopByHopHeaders = [Collections.Generic.HashSet[string]]::new(
    [StringComparer]::OrdinalIgnoreCase)
foreach ($name in @('Authorization', 'Connection', 'Keep-Alive',
        'Proxy-Authenticate', 'Proxy-Authorization', 'TE', 'Trailer',
        'Transfer-Encoding', 'Upgrade', 'Host')) {
    [void]$hopByHopHeaders.Add($name)
}

function Get-SafeUpstreamUri([string]$Base, [string]$RawPath) {
    [Uri]$baseUri = $null
    if (-not [Uri]::TryCreate($Base, [UriKind]::Absolute, [ref]$baseUri) -or
        $baseUri.Scheme -cne 'http' -or -not $baseUri.IsLoopback -or
        -not [string]::IsNullOrEmpty($baseUri.UserInfo) -or
        -not [string]::IsNullOrEmpty($baseUri.Query) -or
        -not [string]::IsNullOrEmpty($baseUri.Fragment) -or
        [string]::IsNullOrEmpty($RawPath) -or -not $RawPath.StartsWith('/')) {
        throw 'OGC CITE authenticated forwarder upstream is invalid'
    }
    [Uri]::new($baseUri, $RawPath)
}

function Get-OgcOperation([string]$RawUrl, [byte[]]$Body) {
    # TEAM Engine receives a GetCapabilities URL and retains that URL's query when it sends
    # later XML POST operations. The entity body is authoritative for an XML POST; consulting
    # the stale REQUEST=GetCapabilities query first would incorrectly forward every write with
    # the reader credential. Malformed or absent bodies still fall back to the KVP request.
    if ($null -ne $Body -and $Body.Length -gt 0) {
        $settings = [Xml.XmlReaderSettings]::new()
        $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
        $settings.XmlResolver = $null
        $settings.MaxCharactersInDocument = $MaximumRequestBytes
        $stream = [IO.MemoryStream]::new($Body, $false)
        $reader = $null
        try {
            $reader = [Xml.XmlReader]::Create($stream, $settings)
            while ($reader.Read()) {
                if ($reader.NodeType -eq [Xml.XmlNodeType]::Element) {
                    return $reader.LocalName
                }
            }
        } catch [Xml.XmlException] {
            # A malformed entity cannot authorize a write; use the bounded KVP fallback.
        } finally {
            if ($null -ne $reader) { $reader.Dispose() }
            $stream.Dispose()
        }
    }

    $query = [Uri]::new('http://127.0.0.1' + $RawUrl).Query
    $parameters = [Web.HttpUtility]::ParseQueryString($query)
    foreach ($pair in $parameters.AllKeys) {
        if ($null -ne $pair -and $pair.Equals('REQUEST', [StringComparison]::OrdinalIgnoreCase)) {
            return $parameters[$pair]
        }
    }
    return ''
}

function Select-ForwardAuthorization(
    [string]$RawUrl,
    [byte[]]$Body,
    [string]$ReaderAuthorization,
    [string]$AdminAuthorization
) {
    $operation = Get-OgcOperation $RawUrl $Body
    if ($operation -in @('Transaction', 'LockFeature', 'GetFeatureWithLock',
            'CreateStoredQuery', 'DropStoredQuery')) {
        return $AdminAuthorization
    }
    $ReaderAuthorization
}

function Copy-BoundedResponseStream(
    [IO.Stream]$InputStream,
    [IO.Stream]$OutputStream,
    [long]$MaximumBytes
) {
    $buffer = [byte[]]::new(65536)
    [long]$total = 0
    try {
        while (($read = $InputStream.Read($buffer, 0, $buffer.Length)) -gt 0) {
            if ($total -gt ($MaximumBytes - $read)) {
                throw 'OGC CITE forwarded response exceeds the body limit'
            }
            $OutputStream.Write($buffer, 0, $read)
            $total += $read
        }
    } finally {
        [Array]::Clear($buffer, 0, $buffer.Length)
    }
    $total
}

if ($SelfTest) {
    $safe = Get-SafeUpstreamUri 'http://127.0.0.1:18080' '/ows?SERVICE=WFS'
    $rejected = $false
    try { [void](Get-SafeUpstreamUri 'https://example.invalid' '/ows') } catch {
        $rejected = $true
    }
    $reader = 'Bearer reader-self-test'
    $admin = 'Bearer admin-self-test'
    $transaction = [Text.Encoding]::UTF8.GetBytes(
        '<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0"/>')
    $getFeature = [Text.Encoding]::UTF8.GetBytes(
        '<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0"/>')
    $dropStoredUtf16 = [Text.Encoding]::Unicode.GetBytes(
        '<?xml version="1.0" encoding="utf-16"?><wfs:DropStoredQuery xmlns:wfs="http://www.opengis.net/wfs/2.0" id="self-test"/>')
    $insertUtf8Bom = [Text.UTF8Encoding]::new($true).GetPreamble() +
        [Text.Encoding]::UTF8.GetBytes(
            '<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0"/>')
    if ($safe.AbsoluteUri -cne 'http://127.0.0.1:18080/ows?SERVICE=WFS' -or
        -not $rejected -or -not $hopByHopHeaders.Contains('Authorization')) {
        throw 'OGC CITE authenticated forwarder self-test failed'
    }
    if ((Select-ForwardAuthorization '/ows?SERVICE=WFS&REQUEST=GetFeature' @() $reader $admin) -cne $reader -or
        (Select-ForwardAuthorization '/ows' $transaction $reader $admin) -cne $admin -or
        (Select-ForwardAuthorization '/ows?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0' `
            $transaction $reader $admin) -cne $admin -or
        (Select-ForwardAuthorization '/ows?SERVICE=WFS&REQUEST=Transaction&VERSION=2.0.0' `
            $getFeature $reader $admin) -cne $reader -or
        (Select-ForwardAuthorization '/ows' $dropStoredUtf16 $reader $admin) -cne $admin -or
        (Select-ForwardAuthorization '/ows' $insertUtf8Bom $reader $admin) -cne $admin -or
        (Select-ForwardAuthorization '/ows?SERVICE=WFS&REQUEST=LockFeature' @() $reader $admin) -cne $admin) {
        throw 'OGC CITE authenticated forwarder authorization boundary self-test failed'
    }
    $largeBody = [byte[]]::new(262488)
    for ($index = 0; $index -lt $largeBody.Length; $index++) {
        $largeBody[$index] = [byte]($index % 251)
    }
    $input = [IO.MemoryStream]::new($largeBody, $false)
    $output = [IO.MemoryStream]::new()
    try {
        $copied = Copy-BoundedResponseStream $input $output 1MB
        if ($copied -ne $largeBody.Length -or
            -not [Linq.Enumerable]::SequenceEqual[byte]($largeBody, $output.ToArray())) {
            throw 'OGC CITE authenticated forwarder response self-test failed'
        }
    } finally {
        $input.Dispose()
        $output.Dispose()
        [Array]::Clear($largeBody, 0, $largeBody.Length)
    }
    Write-Output 'OGC_CITE_AUTH_FORWARDER_SELF_TEST=PASS'
    Write-Output 'OGC_CITE_AUTH_FORWARDER_RESPONSE_SELF_TEST=PASS'
    exit 0
}

$readerAuthorization = [Environment]::GetEnvironmentVariable(
    'TASTEGEO_CITE_FORWARD_AUTHORIZATION', 'Process')
$adminAuthorization = [Environment]::GetEnvironmentVariable(
    'TASTEGEO_CITE_FORWARD_ADMIN_AUTHORIZATION', 'Process')
foreach ($authorization in @($readerAuthorization, $adminAuthorization)) {
if ([string]::IsNullOrWhiteSpace($authorization) -or
    $authorization.Length -gt 8192 -or
    $authorization -notmatch '^Bearer [A-Za-z0-9._~-]+$') {
    throw 'OGC CITE authenticated forwarder credential is missing or invalid'
}
}
[void](Get-SafeUpstreamUri $UpstreamBase '/')

$handler = [Net.Http.HttpClientHandler]::new()
$handler.AllowAutoRedirect = $false
$handler.UseCookies = $false
$handler.AutomaticDecompression = [Net.DecompressionMethods]::None
$client = [Net.Http.HttpClient]::new($handler, $true)
$client.Timeout = [TimeSpan]::FromMinutes(5)
$listener = [Net.HttpListener]::new()
$listener.Prefixes.Add("http://127.0.0.1:$ListenPort/")
$listener.Start()
Write-Output 'OGC_CITE_AUTH_FORWARDER_READY=PASS'

try {
    while ($listener.IsListening) {
        $context = $listener.GetContext()
        try {
            if (-not $context.Request.RemoteEndPoint.Address.Equals(
                    [Net.IPAddress]::Loopback) -and
                -not $context.Request.RemoteEndPoint.Address.Equals(
                    [Net.IPAddress]::IPv6Loopback)) {
                $context.Response.StatusCode = 403
                $context.Response.Close()
                continue
            }
            $upstream = Get-SafeUpstreamUri $UpstreamBase $context.Request.RawUrl
            $message = [Net.Http.HttpRequestMessage]::new(
                [Net.Http.HttpMethod]::new($context.Request.HttpMethod), $upstream)
            try {
                [byte[]]$bodyBytes = @()
                if ($context.Request.HasEntityBody) {
                    $memory = [IO.MemoryStream]::new()
                    try {
                        $buffer = [byte[]]::new(65536)
                        [long]$total = 0
                        while (($read = $context.Request.InputStream.Read(
                                    $buffer, 0, $buffer.Length)) -gt 0) {
                            if ($total -gt ($MaximumRequestBytes - $read)) {
                                throw 'OGC CITE forwarded request exceeds the body limit'
                            }
                            $memory.Write($buffer, 0, $read)
                            $total += $read
                        }
                        $bodyBytes = $memory.ToArray()
                        $message.Content = [Net.Http.ByteArrayContent]::new($bodyBytes)
                    } finally {
                        if ($null -ne $buffer) { [Array]::Clear($buffer, 0, $buffer.Length) }
                        $memory.Dispose()
                    }
                }
                foreach ($name in $context.Request.Headers.AllKeys) {
                    if ($hopByHopHeaders.Contains($name)) { continue }
                    $headerValues = @($context.Request.Headers.GetValues($name))
                    if ($null -ne $message.Content -and $name.StartsWith('Content-',
                            [StringComparison]::OrdinalIgnoreCase)) {
                        [void]$message.Content.Headers.TryAddWithoutValidation($name, $headerValues)
                    } else {
                        [void]$message.Headers.TryAddWithoutValidation($name, $headerValues)
                    }
                }
                $authorization = Select-ForwardAuthorization $context.Request.RawUrl `
                    $bodyBytes $readerAuthorization $adminAuthorization
                [void]$message.Headers.TryAddWithoutValidation('Authorization', $authorization)
                $response = $client.SendAsync($message,
                    [Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
                try {
                    $context.Response.StatusCode = [int]$response.StatusCode
                    foreach ($header in $response.Headers) {
                        if (-not $hopByHopHeaders.Contains($header.Key)) {
                            $context.Response.Headers[$header.Key] = $header.Value -join ', '
                        }
                    }
                    foreach ($header in $response.Content.Headers) {
                        if (-not $hopByHopHeaders.Contains($header.Key) -and
                            -not $header.Key.Equals('Content-Length',
                                [StringComparison]::OrdinalIgnoreCase)) {
                            $context.Response.Headers[$header.Key] = $header.Value -join ', '
                        }
                    }
                    $contentLength = $response.Content.Headers.ContentLength
                    if ($null -ne $contentLength) {
                        if ($contentLength -lt 0 -or $contentLength -gt $MaximumResponseBytes) {
                            throw 'OGC CITE forwarded response exceeds the body limit'
                        }
                        $context.Response.ContentLength64 = $contentLength
                    } else {
                        $context.Response.SendChunked = $true
                    }
                    $stream = $response.Content.ReadAsStream()
                    try {
                        $copied = Copy-BoundedResponseStream $stream `
                            $context.Response.OutputStream $MaximumResponseBytes
                        if ($null -ne $contentLength -and $copied -ne $contentLength) {
                            throw 'OGC CITE forwarded response length changed during transfer'
                        }
                    } finally {
                        $stream.Dispose()
                    }
                } finally { $response.Dispose() }
            } finally { $message.Dispose() }
            if ($null -ne $bodyBytes -and $bodyBytes.Length -gt 0) {
                [Array]::Clear($bodyBytes, 0, $bodyBytes.Length)
            }
            $context.Response.Close()
        } catch {
            try {
                if ($context.Response.OutputStream.CanWrite) {
                    $context.Response.StatusCode = 502
                    $context.Response.Close()
                }
            } catch { }
        }
    }
} finally {
    $authorization = $null
    $readerAuthorization = $null
    $adminAuthorization = $null
    $listener.Close()
    $client.Dispose()
}

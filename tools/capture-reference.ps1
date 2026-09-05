param(
    [string]$RequestManifest = (Join-Path $PSScriptRoot '..\tests\fixtures\requests\core-baseline.json'),
    [string]$OutputRoot = (Join-Path $PSScriptRoot '..\tests\fixtures\reference'),
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env'),
    [ValidatePattern('^[A-Z][A-Z0-9_]{0,63}$')][string]$BaseUrlVariable = 'REFERENCE_URL',
    [ValidatePattern('^$|^[A-Z][A-Z0-9_]{0,63}$')][string]$AuthorizationTokenVariable = '',
    [ValidatePattern('^$|^[A-Z][A-Z0-9_]{0,63}$')][string]$AuthorizationValueVariable = '',
    [ValidateRange(1, 120)][int]$TimeoutSeconds = 45,
    [ValidateRange(1, 3)][int]$MaxAttempts = 2
)

$ErrorActionPreference = 'Stop'

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

function Protect-Text([string]$Text, [string[]]$Secrets) {
    $safe = $Text.Replace("`r`n", "`n")
    foreach ($secret in $Secrets) {
        if (-not [string]::IsNullOrWhiteSpace($secret)) { $safe = $safe.Replace($secret, '${REDACTED}') }
    }
    $safe = [regex]::Replace($safe, '(?i)(password|passwd|token|secret|api[_-]?key)\s*([:=])\s*[^\s"''<&]+', '$1$2${REDACTED}')
    return $safe
}

$baseValue = Get-Setting $BaseUrlVariable
if ([string]::IsNullOrWhiteSpace($baseValue)) { throw "$BaseUrlVariable is missing" }
$baseUri = [Uri]$baseValue
$manifest = Get-Content -LiteralPath $RequestManifest -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 32
if ($manifest.schema_version -ne 1) { throw 'Unsupported request manifest schema' }

$secrets = [Collections.Generic.List[string]]::new()
foreach ($name in @($BaseUrlVariable,'REFERENCE_URL','POSTGIS_URL','GEOSERVER_SOURCE','RUST_PROJECT','GEOSERVER_DATA_DIR')) {
    $value = Get-Setting $name
    if (-not [string]::IsNullOrWhiteSpace($value)) { $secrets.Add($value) }
}
$secrets.Add($baseUri.GetLeftPart([UriPartial]::Authority))
$authorizationToken = $null
$authorizationHeader = $null
if (-not [string]::IsNullOrWhiteSpace($AuthorizationTokenVariable) -and
    -not [string]::IsNullOrWhiteSpace($AuthorizationValueVariable)) {
    throw 'authorization token and complete value variables are mutually exclusive'
}
if (-not [string]::IsNullOrWhiteSpace($AuthorizationTokenVariable)) {
    $authorizationToken = Get-Setting $AuthorizationTokenVariable
    if ([string]::IsNullOrWhiteSpace($authorizationToken)) { throw "$AuthorizationTokenVariable is missing" }
    if ($authorizationToken.Length -gt 8192 -or $authorizationToken -match '[\x00-\x20\x7f]') {
        throw "$AuthorizationTokenVariable is invalid"
    }
    $secrets.Add($authorizationToken)
    $authorizationHeader = "Bearer $authorizationToken"
}
if (-not [string]::IsNullOrWhiteSpace($AuthorizationValueVariable)) {
    $authorizationHeader = Get-Setting $AuthorizationValueVariable
    if ([string]::IsNullOrWhiteSpace($authorizationHeader)) { throw "$AuthorizationValueVariable is missing" }
    if ($authorizationHeader.Length -gt 8192 -or
        $authorizationHeader -notmatch '^(?:Basic [A-Za-z0-9+/]+={0,2}|Bearer [A-Za-z0-9._~+/-]+=*)$') {
        throw "$AuthorizationValueVariable is invalid"
    }
    $secrets.Add($authorizationHeader)
    $secrets.Add(($authorizationHeader -split ' ', 2)[1])
}

New-Item -ItemType Directory -Path $OutputRoot -Force | Out-Null
$summary = [Collections.Generic.List[object]]::new()
foreach ($request in $manifest.requests) {
    if ($request.method -notin @('GET','POST')) { throw "$($request.id): unsupported request method" }
    if ($request.path -notmatch '^/[A-Za-z0-9/_.:-]*$' -or $request.path.Contains('..')) { throw "$($request.id): unsafe request path" }
    if ($request.raw_query) {
        if ([string]$request.raw_query -notmatch '^[A-Za-z0-9%&=+_.~-]{1,4096}$') { throw "$($request.id): unsafe raw query" }
        $queryString = [string]$request.raw_query
    } else {
        $pairs = foreach ($property in $request.query.psobject.Properties | Sort-Object Name) {
            '{0}={1}' -f [Uri]::EscapeDataString($property.Name), [Uri]::EscapeDataString([string]$property.Value)
        }
        $queryString = $pairs -join '&'
    }
    $builder = [UriBuilder]::new($baseUri)
    $builder.Path = ($baseUri.AbsolutePath.TrimEnd('/') + '/' + $request.path.TrimStart('/'))
    $builder.Query = $queryString
    $requestBody = $null
    $requestContentType = $null
    if ($request.method -eq 'POST') {
        $requestBody = [string]$request.request_body
        $requestContentType = [string]$request.request_content_type
        if ([string]::IsNullOrWhiteSpace($requestBody) -or [Text.Encoding]::UTF8.GetByteCount($requestBody) -gt 65536) { throw "$($request.id): invalid POST body" }
        if ($requestContentType -notin @('application/xml','text/xml')) { throw "$($request.id): unsafe POST content type" }
        if ($requestBody -match '(?is)<!DOCTYPE|<!ENTITY|<\?[^x]|<\?(?:x(?!ml\s))') { throw "$($request.id): unsafe POST XML" }
        if ($requestBody -notmatch '(?is)^\s*(?:<\?xml\s[^?]*\?>\s*)?<(?:(?:[A-Za-z_][A-Za-z0-9_.-]*):)?(GetCapabilities|DescribeFeatureType|GetFeature|GetPropertyValue|GetMap|GetFeatureInfo|GetLegendGraphic|DescribeLayer|GetTile|DescribeCoverage|GetCoverage)(?:\s|/?>)') { throw "$($request.id): POST operation is not read-only" }
    } elseif ($null -ne $request.request_body -or $null -ne $request.request_content_type) {
        throw "$($request.id): GET must not include a body"
    }
    $stopwatch = [Diagnostics.Stopwatch]::StartNew()
    $response = $null
    for ($attempt = 1; $attempt -le $MaxAttempts; $attempt++) {
        try {
            $requestHeaders = @{ Accept = 'application/xml,text/xml;q=0.9,*/*;q=0.1' }
            if ($null -ne $authorizationHeader) { $requestHeaders.Authorization = $authorizationHeader }
            if ($request.method -eq 'POST') {
                $response = Invoke-WebRequest -Uri $builder.Uri -Method Post -Body $requestBody -ContentType $requestContentType -TimeoutSec $TimeoutSeconds -MaximumRedirection 3 -SkipHttpErrorCheck -Headers $requestHeaders
            } else {
                $response = Invoke-WebRequest -Uri $builder.Uri -Method Get -TimeoutSec $TimeoutSeconds -MaximumRedirection 3 -SkipHttpErrorCheck -Headers $requestHeaders
            }
            break
        } catch {
            if ($attempt -eq $MaxAttempts) { throw "$($request.id): reference request failed after bounded retries" }
        }
    }
    $stopwatch.Stop()

    $fixtureDirectory = Join-Path $OutputRoot $request.id
    New-Item -ItemType Directory -Path $fixtureDirectory -Force | Out-Null
    if ($request.body_kind -in @('image', 'binary')) {
        $bodyBytes = if ($response.Content -is [byte[]]) { [byte[]]$response.Content } else { [Text.Encoding]::GetEncoding('ISO-8859-1').GetBytes([string]$response.Content) }
        [IO.File]::WriteAllBytes((Join-Path $fixtureDirectory 'body.raw'), $bodyBytes)
        [IO.File]::WriteAllBytes((Join-Path $fixtureDirectory 'body.normalized'), $bodyBytes)
    } else {
        $body = if ($response.Content -is [byte[]]) { [Text.Encoding]::UTF8.GetString($response.Content) } else { [string]$response.Content }
        $safeBody = Protect-Text $body $secrets
        [IO.File]::WriteAllText((Join-Path $fixtureDirectory 'body.raw'), $safeBody, (New-Object Text.UTF8Encoding($false)))
        $normalized = $safeBody.Trim() + "`n"
        [IO.File]::WriteAllText((Join-Path $fixtureDirectory 'body.normalized'), $normalized, (New-Object Text.UTF8Encoding($false)))
    }
    $bodyHash = (Get-FileHash -LiteralPath (Join-Path $fixtureDirectory 'body.normalized') -Algorithm SHA256).Hash.ToLowerInvariant()

    $contentType = [string]$response.Headers['Content-Type']
    $metadata = [ordered]@{
        schema_version = 1
        request_id = $request.id
        feature_id = $request.feature_id
        expected_kind = $request.expected_kind
        method = $request.method
        path = $request.path
        query = $(if ($request.raw_query) { '${RAW_QUERY_IN_MANIFEST}' } else { $request.query })
        request_body = $(if ($request.method -eq 'POST') { '${BODY_IN_MANIFEST}' } else { $null })
        request_content_type = $(if ($request.method -eq 'POST') { $requestContentType } else { $null })
        status = [int]$response.StatusCode
        content_type = Protect-Text $contentType $secrets
        body_kind = $request.body_kind
        body_sha256 = $bodyHash
        variable_metrics = [ordered]@{ elapsed_ms = $stopwatch.ElapsedMilliseconds }
        removed_headers = @('Authorization','Cookie','Set-Cookie','Date','Server','Content-Length','Transfer-Encoding')
    }
    $metadata | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath (Join-Path $fixtureDirectory 'metadata.json') -Encoding utf8
    $summary.Add([pscustomobject]@{ request_id = $request.id; feature_id = $request.feature_id; status = [int]$response.StatusCode; content_type = $metadata.content_type; body_sha256 = $bodyHash })
    Write-Output "CAPTURED $($request.id) STATUS=$([int]$response.StatusCode)"
}
$summary | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputRoot 'index.json') -Encoding utf8
Write-Output "CAPTURE_COUNT=$($summary.Count)"
$global:LASTEXITCODE = 0

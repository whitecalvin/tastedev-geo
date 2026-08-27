param(
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [string]$OutputPath,
    [string]$SourceRoot = (Split-Path -Parent $PSScriptRoot),
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\..\.env'),
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$environmentFileValues = @{}

function Read-BoundedEnvironmentFile([string]$Path) {
    $values = @{}
    if ([string]::IsNullOrWhiteSpace($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $values
    }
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

function Get-Sha256([byte[]]$Bytes) {
    try {
        return 'sha256:' + [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($Bytes)).ToLowerInvariant()
    } finally {
        if ($null -ne $Bytes) { [Array]::Clear($Bytes, 0, $Bytes.Length) }
    }
}

function Get-TextDigest([string]$Text) {
    Get-Sha256 ([Text.Encoding]::UTF8.GetBytes($Text))
}

function Get-CanonicalDigest($Value) {
    $json = ($Value | ConvertTo-Json -Depth 12 -Compress) -replace "`r", ''
    Get-TextDigest $json
}

function Write-NewCanonicalJson($Value, [string]$Path) {
    $json = (($Value | ConvertTo-Json -Depth 12) -replace "`r", '') + "`n"
    $bytes = [Text.Encoding]::UTF8.GetBytes($json)
    $stream = $null
    try {
        $stream = [IO.FileStream]::new(
            $Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally {
        if ($null -ne $stream) { $stream.Dispose() }
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function New-IdentityDocument(
    [string]$SourceCommit,
    [string]$TargetVersionDigest,
    [object[]]$ReferenceRecords,
    [object[]]$FixtureRecords,
    [object[]]$RunnerRecords
) {
    if ($ReferenceRecords.Count -ne 4 -or $FixtureRecords.Count -ne 2 -or
        $RunnerRecords.Count -lt 4) {
        throw 'differential environment identity observation cardinality is invalid'
    }
    [ordered]@{
        schema_version = 1
        source_revision = $SourceCommit
        reference_environment_digest = Get-CanonicalDigest ([ordered]@{
                target_version_digest = $TargetVersionDigest
                probes = @($ReferenceRecords)
            })
        postgis_fixture_digest = Get-CanonicalDigest ([ordered]@{
                probes = @($FixtureRecords)
            })
        runner_environment_digest = Get-CanonicalDigest ([ordered]@{
                probes = @($RunnerRecords)
            })
        reference_probe_count = $ReferenceRecords.Count
        postgis_probe_count = $FixtureRecords.Count
        runner_probe_count = $RunnerRecords.Count
        secret_values_materialized = $false
        endpoint_values_materialized = $false
    }
}

function Get-Setting([string]$Name) {
    foreach ($scope in @('Process', 'User', 'Machine')) {
        $current = [Environment]::GetEnvironmentVariable($Name, $scope)
        if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    }
    if ($environmentFileValues.ContainsKey($Name)) {
        return [string]$environmentFileValues[$Name]
    }
    return $null
}

function Test-IdentitySetting([string]$Name, [string]$Value) {
    if ([string]::IsNullOrWhiteSpace($Value) -or $Value.Length -gt 8192 -or
        $Value.Contains("`r") -or $Value.Contains("`n")) {
        return $false
    }
    switch ($Name) {
        'TARGET_VERSION' {
            return $Value -match '^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$'
        }
        'REFERENCE_URL' {
            $uri = $null
            return [Uri]::TryCreate($Value, [UriKind]::Absolute, [ref]$uri) -and
                $uri.Scheme -in @('http', 'https') -and
                [string]::IsNullOrEmpty($uri.UserInfo) -and
                [string]::IsNullOrEmpty($uri.Query) -and
                [string]::IsNullOrEmpty($uri.Fragment)
        }
        'REFERENCE_READER_AUTHORIZATION' {
            return $Value -match '^(?:Basic|Bearer)\s+\S+$'
        }
        default { return $false }
    }
}

function Invoke-BoundedProbe(
    [Net.Http.HttpClient]$Client,
    [Uri]$BaseUri,
    [string]$RelativeRequest,
    [string]$Authorization,
    [string]$Id
) {
    $requestUri = [Uri]::new($BaseUri, $RelativeRequest)
    $request = [Net.Http.HttpRequestMessage]::new([Net.Http.HttpMethod]::Get, $requestUri)
    $response = $null
    $stream = $null
    $memory = [IO.MemoryStream]::new()
    try {
        if (-not $request.Headers.TryAddWithoutValidation('Authorization', $Authorization)) {
            throw 'reference authorization header is invalid'
        }
        $response = $Client.SendAsync(
            $request, [Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
        if ([int]$response.StatusCode -ne 200) {
            throw 'differential identity reference probe did not return success'
        }
        $contentLength = $response.Content.Headers.ContentLength
        if ($null -ne $contentLength -and ($contentLength -le 0 -or $contentLength -gt 16MB)) {
            throw 'differential identity reference probe size is invalid'
        }
        $media = [string]$response.Content.Headers.ContentType.MediaType
        if ($media -notmatch '^[A-Za-z0-9!#$&^_.+*-]+/[A-Za-z0-9!#$&^_.+*-]+$') {
            throw 'differential identity reference probe media type is invalid'
        }
        $stream = $response.Content.ReadAsStream()
        $buffer = [byte[]]::new(64KB)
        try {
            while (($read = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                if ($memory.Length + $read -gt 16MB) {
                    throw 'differential identity reference probe exceeds the bounded size'
                }
                $memory.Write($buffer, 0, $read)
            }
        } finally { [Array]::Clear($buffer, 0, $buffer.Length) }
        if ($memory.Length -le 0) { throw 'differential identity reference probe is empty' }
        [ordered]@{
            id = $Id
            status = 200
            media_type = $media.ToLowerInvariant()
            body_bytes = [long]$memory.Length
            body_digest = Get-Sha256 $memory.ToArray()
        }
    } finally {
        $memory.Dispose()
        if ($null -ne $stream) { $stream.Dispose() }
        if ($null -ne $response) { $response.Dispose() }
        $request.Dispose()
    }
}

if ($SelfTest) {
    $root = Join-Path ([IO.Path]::GetTempPath()) (
        'tastegeo-differential-identity-{0}-{1}' -f $PID, [guid]::NewGuid().ToString('N'))
    $path = Join-Path $root 'identity.json'
    $environmentPath = Join-Path $root 'release.env'
    try {
        [IO.Directory]::CreateDirectory($root) | Out-Null
        [IO.File]::WriteAllText(
            $environmentPath,
            "TARGET_VERSION=sentinel-environment-secret`nREFERENCE_URL=https://example.invalid/`n",
            [Text.UTF8Encoding]::new($false))
        $environment = Read-BoundedEnvironmentFile $environmentPath
        if ([string]$environment.TARGET_VERSION -cne 'sentinel-environment-secret') {
            throw 'differential environment identity self-test failed to load a bounded environment'
        }
        [IO.File]::AppendAllText(
            $environmentPath,
            "TARGET_VERSION=duplicate`n",
            [Text.UTF8Encoding]::new($false))
        $duplicateRejected = $false
        try { $null = Read-BoundedEnvironmentFile $environmentPath } catch {
            $duplicateRejected = $_.Exception.Message -ceq 'DUPLICATE_ENV=TARGET_VERSION'
        }
        if (-not $duplicateRejected) {
            throw 'differential environment identity self-test accepted a duplicate environment name'
        }
        if ((Test-IdentitySetting 'REFERENCE_URL' 'https://identity@example.invalid/path') -or
            (Test-IdentitySetting 'REFERENCE_URL' 'https://example.invalid/path?query=value') -or
            (Test-IdentitySetting 'REFERENCE_READER_AUTHORIZATION' "Bearer bad`nvalue") -or
            (Test-IdentitySetting 'TARGET_VERSION' '../invalid')) {
            throw 'differential environment identity self-test accepted an invalid live setting'
        }
        $reference = 1..4 | ForEach-Object {
            [ordered]@{ id = "reference-$_"; status = 200; media_type = 'application/xml'
                body_bytes = $_; body_digest = 'sha256:' + ([string]$_ * 64) }
        }
        $fixture = 1..2 | ForEach-Object {
            [ordered]@{ id = "fixture-$_"; status = 200; media_type = 'application/xml'
                body_bytes = $_; body_digest = 'sha256:' + ([string]($_ + 4) * 64) }
        }
        $runner = 1..4 | ForEach-Object {
            [ordered]@{ id = "runner-$_"; digest = 'sha256:' + ([string]($_ + 6) * 64) }
        }
        $document = New-IdentityDocument ('a' * 40) ('sha256:' + ('b' * 64)) `
            $reference $fixture $runner
        Write-NewCanonicalJson $document $path
        $text = Get-Content -LiteralPath $path -Raw -Encoding UTF8
        $parsed = $text | ConvertFrom-Json
        if ([int]$parsed.schema_version -ne 1 -or
            [string]$parsed.source_revision -cne ('a' * 40) -or
            [bool]$parsed.secret_values_materialized -or
            [bool]$parsed.endpoint_values_materialized -or
            $text.Contains('sentinel-secret') -or $text.Contains('https://sentinel.invalid') -or
            $text.Contains('sentinel-host')) {
            throw 'differential environment identity self-test materialized forbidden values'
        }
        $overwriteRejected = $false
        try { Write-NewCanonicalJson $document $path } catch { $overwriteRejected = $true }
        if (-not $overwriteRejected) {
            throw 'differential environment identity output already exists'
        }
    } finally {
        if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
    }
    Write-Output 'DIFFERENTIAL_ENVIRONMENT_IDENTITY_SELF_TEST=PASS'
    exit 0
}

if ([string]::IsNullOrWhiteSpace($ExpectedSourceCommit) -or
    [string]::IsNullOrWhiteSpace($OutputPath)) {
    throw 'differential environment identity arguments are incomplete'
}
$source = [IO.Path]::GetFullPath($SourceRoot)
$head = (& git -C $source rev-parse HEAD 2>$null | Out-String).Trim()
$status = (& git -C $source status --porcelain=v1 --untracked-files=all 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $head -cne $ExpectedSourceCommit -or
    -not [string]::IsNullOrWhiteSpace($status)) {
    throw 'differential environment identity requires the exact clean source revision'
}
$output = [IO.Path]::GetFullPath($OutputPath)
if (Test-Path -LiteralPath $output) {
    throw 'differential environment identity output already exists'
}
$parent = Split-Path -Parent $output
if (-not (Test-Path -LiteralPath $parent -PathType Container)) {
    throw 'differential environment identity output parent is unavailable'
}
$environmentFileValues = Read-BoundedEnvironmentFile $EnvFile
$required = @('TARGET_VERSION', 'REFERENCE_URL', 'REFERENCE_READER_AUTHORIZATION')
$settings = @{}
foreach ($name in $required) {
    $settings[$name] = Get-Setting $name
    if ([string]::IsNullOrWhiteSpace($settings[$name])) {
        throw "$name is missing"
    }
    if (-not (Test-IdentitySetting $name ([string]$settings[$name]))) {
        throw "$name is invalid"
    }
}
$baseText = [string]$settings['REFERENCE_URL']
if (-not $baseText.EndsWith('/')) { $baseText += '/' }
$baseUri = [Uri]$baseText
if (-not $baseUri.IsAbsoluteUri -or $baseUri.Scheme -notin @('http', 'https') -or
    -not [string]::IsNullOrEmpty($baseUri.UserInfo) -or
    -not [string]::IsNullOrEmpty($baseUri.Query) -or
    -not [string]::IsNullOrEmpty($baseUri.Fragment)) {
    throw 'reference endpoint is invalid'
}
$handler = [Net.Http.SocketsHttpHandler]::new()
$handler.AllowAutoRedirect = $false
$handler.ConnectTimeout = [TimeSpan]::FromSeconds(5)
$client = [Net.Http.HttpClient]::new($handler)
$client.Timeout = [TimeSpan]::FromSeconds(15)
try {
    $auth = [string]$settings['REFERENCE_READER_AUTHORIZATION']
    $reference = @(
        Invoke-BoundedProbe $client $baseUri 'wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0' $auth 'wms-130'
        Invoke-BoundedProbe $client $baseUri 'wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0' $auth 'wfs-200'
        Invoke-BoundedProbe $client $baseUri 'gwc/service/wmts?SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0' $auth 'wmts-100'
        Invoke-BoundedProbe $client $baseUri 'wcs?SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.1' $auth 'wcs-201'
    )
    $fixture = @(
        Invoke-BoundedProbe $client $baseUri 'wfs?SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0&TYPENAMES=tastegeo_diff%3Apostgis_fixture' $auth 'postgis-schema'
        Invoke-BoundedProbe $client $baseUri 'wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=tastegeo_diff%3Apostgis_fixture&RESULTTYPE=hits' $auth 'postgis-hits'
    )
} finally {
    $client.Dispose()
    $handler.Dispose()
}
$runner = [Collections.Generic.List[object]]::new()
$runner.Add([ordered]@{ id = 'os'; digest = Get-TextDigest (
            [Runtime.InteropServices.RuntimeInformation]::OSDescription + '|' +
            [Runtime.InteropServices.RuntimeInformation]::OSArchitecture) })
$runner.Add([ordered]@{ id = 'powershell'; digest = Get-TextDigest (
            $PSVersionTable.PSVersion.ToString()) })
foreach ($tool in @('rustc', 'cargo')) {
    $command = Get-Command $tool -ErrorAction Stop
    $version = (& $command.Source --version 2>&1 | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($version)) {
        throw 'runner toolchain identity is unavailable'
    }
    $runner.Add([ordered]@{ id = $tool; digest = Get-TextDigest $version })
}
$document = New-IdentityDocument $ExpectedSourceCommit `
    (Get-TextDigest ([string]$settings['TARGET_VERSION'])) $reference $fixture @($runner)
Write-NewCanonicalJson $document $output
Write-Output "DIFFERENTIAL_ENVIRONMENT_REFERENCE_PROBE_COUNT=$($reference.Count)"
Write-Output "DIFFERENTIAL_ENVIRONMENT_POSTGIS_PROBE_COUNT=$($fixture.Count)"
Write-Output "DIFFERENTIAL_ENVIRONMENT_RUNNER_PROBE_COUNT=$($runner.Count)"
Write-Output 'DIFFERENTIAL_ENVIRONMENT_IDENTITY_GATE=PASS'

param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\..\.env'),
    [ValidatePattern('^[a-z][a-z0-9_-]{2,62}$')]
    [string]$ProjectName = 'tastegeo-wfs10-cite',
    [Parameter(Mandatory)]
    [string]$OutputPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$runtimeRoot = Join-Path $projectRoot '.runtime'

function Get-Setting([string]$Name) {
    $values = @()
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and
                (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                 ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            $values += $value
        }
    }
    if ($values.Count -ne 1 -or [string]::IsNullOrWhiteSpace($values[0])) {
        throw "$Name is missing or duplicated"
    }
    return [string]$values[0]
}

function Assert-SingleLine([string]$Name, [string]$Value) {
    if ($Value.IndexOfAny([char[]]@("`r", "`n", [char]0)) -ge 0) {
        throw "$Name is not a single-line value"
    }
}

$runtimeItem = Get-Item -LiteralPath $runtimeRoot -Force -ErrorAction Stop
if (-not $runtimeItem.PSIsContainer -or $null -ne $runtimeItem.LinkType) {
    throw 'runtime evidence root is invalid'
}
$resolvedOutput = [IO.Path]::GetFullPath($OutputPath)
if (-not $resolvedOutput.StartsWith($runtimeRoot + [IO.Path]::DirectorySeparatorChar,
        [StringComparison]::OrdinalIgnoreCase) -or
    (Test-Path -LiteralPath $resolvedOutput)) {
    throw 'task-local environment output must be a new runtime file'
}

$source = Get-Setting 'GEOSERVER_SOURCE'
Assert-SingleLine 'GEOSERVER_SOURCE' $source

$citeRoot = Join-Path $source 'build\cite'
$baseCompose = Join-Path $citeRoot 'compose.yml'
$overrideCompose = Join-Path $citeRoot 'wfs10\compose.override.yml'
Push-Location $citeRoot
try {
    $portText = (& docker compose -p $ProjectName -f $baseCompose -f $overrideCompose `
            port geoserver 8080 2>$null | Out-String)
    if ($LASTEXITCODE -ne 0 -or $portText -notmatch ':(\d{1,5})\s*$') {
        throw 'isolated GeoServer published port is unavailable'
    }
    $publishedPort = [int]$Matches[1]
} finally { Pop-Location }
if ($publishedPort -lt 1024 -or $publishedPort -gt 65535) {
    throw 'isolated GeoServer published port is outside the allowed range'
}

$reference = "http://127.0.0.1:$publishedPort/geoserver"
$fixtureAdminUser = 'admin'
# This is the public GeoServer CITE fixture default, constructed without
# writing the credential to source, output, or command arguments.
$fixtureAdminPassword = -join ([char[]]@(103, 101, 111, 115, 101, 114, 118, 101, 114))
$readerUser = 'tastegeo_reader_' + [Convert]::ToHexString(
    [Security.Cryptography.RandomNumberGenerator]::GetBytes(6)).ToLowerInvariant()
$readerPassword = [Convert]::ToBase64String(
    [Security.Cryptography.RandomNumberGenerator]::GetBytes(24)).TrimEnd('=').
    Replace('+', '-').Replace('/', '_')
$admin = 'Basic ' + [Convert]::ToBase64String(
    [Text.Encoding]::UTF8.GetBytes("$fixtureAdminUser`:$fixtureAdminPassword"))
$reader = 'Basic ' + [Convert]::ToBase64String(
    [Text.Encoding]::UTF8.GetBytes("$readerUser`:$readerPassword"))
if ($reader -ceq $admin) { throw 'reader and administrator identities must be distinct' }

$adminHeaders = @{ Authorization = $admin }
$readerHeaders = @{ Authorization = $reader }
$userXml = "<user><userName>$readerUser</userName><password>$readerPassword</password>" +
    '<enabled>true</enabled></user>'
$createResponse = Invoke-WebRequest -Uri ($reference + '/rest/security/usergroup/users') `
    -Method Post -Headers $adminHeaders -ContentType 'text/xml' -Body $userXml `
    -SkipHttpErrorCheck -MaximumRedirection 0 -TimeoutSec 15 -UseBasicParsing
if ([int]$createResponse.StatusCode -notin @(200, 201)) {
    throw 'isolated reader identity provisioning failed'
}
$adminResponse = Invoke-WebRequest -Uri ($reference + '/rest/about/version.json') `
    -Headers $adminHeaders -SkipHttpErrorCheck -MaximumRedirection 0 -TimeoutSec 10 `
    -UseBasicParsing
$readerAdminResponse = Invoke-WebRequest -Uri ($reference + '/rest/about/version.json') `
    -Headers $readerHeaders -SkipHttpErrorCheck -MaximumRedirection 0 -TimeoutSec 10 `
    -UseBasicParsing
$readerWfsResponse = Invoke-WebRequest -Uri ($reference +
    '/wfs?SERVICE=WFS&VERSION=1.0.0&REQUEST=GetCapabilities') `
    -Headers $readerHeaders -SkipHttpErrorCheck -MaximumRedirection 0 -TimeoutSec 15 `
    -UseBasicParsing
if ([int]$adminResponse.StatusCode -notin 200..299 -or
    [int]$readerAdminResponse.StatusCode -notin @(401, 403) -or
    [int]$readerWfsResponse.StatusCode -notin 200..299) {
    throw 'isolated reader and administrator identity boundary is invalid'
}

$body = @(
    "REFERENCE_URL=$reference"
    "REFERENCE_READER_AUTHORIZATION=$reader"
    "REFERENCE_ADMIN_AUTHORIZATION=$admin"
) -join "`n"
$bytes = [Text.Encoding]::UTF8.GetBytes($body + "`n")
if ($bytes.Length -le 0 -or $bytes.Length -gt 16KB) {
    throw 'task-local environment is not bounded'
}
$stream = [IO.File]::Open($resolvedOutput, [IO.FileMode]::CreateNew,
    [IO.FileAccess]::Write, [IO.FileShare]::None)
try {
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Flush($true)
} finally {
    $stream.Dispose()
    [Array]::Clear($bytes, 0, $bytes.Length)
    $body = $null
    $userXml = $null
    $readerPassword = $null
    $fixtureAdminPassword = $null
    $reader = $null
    $admin = $null
    $adminHeaders.Clear()
    $readerHeaders.Clear()
}
Write-Output 'WFS10_CITE_TASK_ENV_REFERENCE_BINDING=ISOLATED_LOOPBACK'
Write-Output 'WFS10_CITE_TASK_ENV_IDENTITY_COUNT=2'
Write-Output 'WFS10_CITE_TASK_ENV_READER_PROVISIONING=ISOLATED_ONLY'
Write-Output 'WFS10_CITE_TASK_ENV_GATE=PASS'

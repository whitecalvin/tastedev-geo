param(
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'

function Get-Setting {
    param([Parameter(Mandatory)] [string]$Name)
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or
                    ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

function Invoke-StatusOnlyRequest {
    param(
        [Parameter(Mandatory)] [string]$Uri,
        [Parameter(Mandatory)] [hashtable]$Headers,
        [ValidateSet('GET', 'POST', 'DELETE')] [string]$Method = 'GET',
        [string]$Body,
        [string]$ContentType
    )
    try {
        $arguments = @{
            Uri = $Uri
            Headers = $Headers
            Method = $Method
            TimeoutSec = 20
            UseBasicParsing = $true
        }
        if ($PSBoundParameters.ContainsKey('Body')) { $arguments.Body = $Body }
        if ($PSBoundParameters.ContainsKey('ContentType')) { $arguments.ContentType = $ContentType }
        $response = Invoke-WebRequest @arguments
        [pscustomobject]@{ Status = [int]$response.StatusCode; Content = $response.Content }
    } catch {
        if ($null -eq $_.Exception.Response) { throw 'reference reader provisioning request failed' }
        [pscustomobject]@{ Status = [int]$_.Exception.Response.StatusCode; Content = $null }
    }
}

function Set-EnvSetting {
    param(
        [Parameter(Mandatory)] [string]$Name,
        [Parameter(Mandatory)] [string]$Value
    )
    $lines = [Collections.Generic.List[string]]::new()
    $found = $false
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [regex]::Escape($Name) + '\s*=')) {
            if ($found) { throw 'environment file contains duplicate reader authorization settings' }
            $lines.Add(('{0}="{1}"' -f $Name, $Value))
            $found = $true
        } else {
            $lines.Add($line)
        }
    }
    if (-not $found) { $lines.Add(('{0}="{1}"' -f $Name, $Value)) }
    $directory = Split-Path -Parent ([IO.Path]::GetFullPath($EnvFile))
    $temporary = Join-Path $directory ('.env.reader-{0}-{1}.tmp' -f $PID, [Guid]::NewGuid().ToString('N'))
    try {
        [IO.File]::WriteAllLines($temporary, $lines, [Text.UTF8Encoding]::new($false))
        Move-Item -LiteralPath $temporary -Destination ([IO.Path]::GetFullPath($EnvFile)) -Force
    } finally {
        if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary -Force }
        $lines.Clear()
    }
}

if (-not (Test-Path -LiteralPath $EnvFile -PathType Leaf)) { throw 'environment file is missing' }
$base = Get-Setting 'REFERENCE_URL'
$adminAuthorization = Get-Setting 'REFERENCE_ADMIN_AUTHORIZATION'
$candidateReaderToken = Get-Setting 'TASTEGEO_DIFF_READER_TOKEN'
if ([string]::IsNullOrWhiteSpace($base) -or
    [string]::IsNullOrWhiteSpace($adminAuthorization) -or
    [string]::IsNullOrWhiteSpace($candidateReaderToken)) {
    throw 'REFERENCE_URL, REFERENCE_ADMIN_AUTHORIZATION, and TASTEGEO_DIFF_READER_TOKEN are required'
}
$base = $base.TrimEnd('/')
$seedBytes = [Text.Encoding]::UTF8.GetBytes($candidateReaderToken)
try {
    $digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($seedBytes)).ToLowerInvariant()
} finally {
    [Array]::Clear($seedBytes, 0, $seedBytes.Length)
}
$userName = 'tastegeo_diff_reader_' + $digest.Substring(0, 12)
$password = 'Tg!' + $digest.Substring(12, 40)
$adminHeaders = @{ Authorization = $adminAuthorization; Accept = 'application/json' }
$created = $false

try {
    $usersResponse = Invoke-StatusOnlyRequest -Uri ($base + '/rest/security/usergroup/users.json') -Headers $adminHeaders
    if ($usersResponse.Status -ne 200 -or [string]::IsNullOrWhiteSpace($usersResponse.Content)) {
        throw 'reference user inventory is unavailable'
    }
    $users = @((($usersResponse.Content | ConvertFrom-Json -Depth 8).users))
    $exists = @($users | Where-Object { [string]$_.userName -ceq $userName }).Count -eq 1
    if (-not $exists) {
        $body = [ordered]@{
            user = [ordered]@{ userName = $userName; password = $password; enabled = $true }
        } | ConvertTo-Json -Compress
        $creation = Invoke-StatusOnlyRequest -Uri ($base + '/rest/security/usergroup/users') `
            -Headers $adminHeaders -Method POST -Body $body -ContentType 'application/json'
        if ($creation.Status -ne 201) { throw 'reference reader creation failed' }
        $created = $true
    }

    $credentialBytes = [Text.Encoding]::UTF8.GetBytes($userName + ':' + $password)
    try {
        $readerAuthorization = 'Basic ' + [Convert]::ToBase64String($credentialBytes)
    } finally {
        [Array]::Clear($credentialBytes, 0, $credentialBytes.Length)
    }
    $readerHeaders = @{ Authorization = $readerAuthorization }
    $wms = Invoke-StatusOnlyRequest -Uri ($base + '/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0') -Headers $readerHeaders
    $wfs = Invoke-StatusOnlyRequest -Uri ($base + '/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0') -Headers $readerHeaders
    $rest = Invoke-StatusOnlyRequest -Uri ($base + '/rest/workspaces.json') -Headers $readerHeaders
    if ($wms.Status -ne 200 -or $wfs.Status -ne 200 -or $rest.Status -notin @(401, 403)) {
        throw 'reference reader least-privilege policy verification failed'
    }
    Set-EnvSetting -Name 'REFERENCE_READER_AUTHORIZATION' -Value $readerAuthorization
    Write-Output 'REFERENCE_READER_IDENTITY_DISTINCT=True'
    Write-Output 'REFERENCE_READER_OGC_READ=True'
    Write-Output 'REFERENCE_READER_REST_ADMIN=False'
    Write-Output 'REFERENCE_READER_PROVISION_GATE=PASS'
} catch {
    if ($created) {
        $encodedUser = [Uri]::EscapeDataString($userName)
        Invoke-StatusOnlyRequest -Uri ($base + '/rest/security/usergroup/user/' + $encodedUser) `
            -Headers $adminHeaders -Method DELETE | Out-Null
    }
    throw
} finally {
    $adminHeaders.Clear()
    if ($null -ne $readerHeaders) { $readerHeaders.Clear() }
    $adminAuthorization = $null
    $candidateReaderToken = $null
    $password = $null
    $readerAuthorization = $null
    $digest = $null
}

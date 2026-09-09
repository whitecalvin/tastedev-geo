param(
    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+(?:[-+][A-Za-z0-9.-]+)?$')]
    [string]$Version,
    [Parameter(Mandatory)]
    [string]$ServerBinaryPath,
    [Parameter(Mandatory)]
    [string]$ServerConfigPath,
    [Parameter(Mandatory)]
    [string]$ServerEnvironmentPath,
    [Parameter(Mandatory)]
    [string]$AdminStandaloneDirectory,
    [Parameter(Mandatory)]
    [string]$AdminEnvironmentPath,
    [string]$NodePath = '',
    [string]$NssmPath = '',
    [string]$LogDirectory = "$env:ProgramData\TasteGeo\logs",
    [ValidateRange(1024, 65535)]
    [int]$AdminPort = 3000,
    [ValidateSet('NT AUTHORITY\LocalService', 'NT AUTHORITY\NetworkService')]
    [string]$ServiceAccount = 'NT AUTHORITY\LocalService',
    [switch]$Apply
)

$ErrorActionPreference = 'Stop'

function Get-RegularFile([string]$Path, [string]$Label, [int64]$MaximumBytes = 1GB) {
    if (-not [IO.Path]::IsPathFullyQualified($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "$Label is unavailable"
    }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Label is invalid"
    }
    return $item
}

function Get-EnvironmentEntries([string]$Path, [string[]]$ForbiddenNames) {
    $file = Get-RegularFile $Path 'environment file' 1MB
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    if ($bytes -contains 0) { throw 'environment file contains a NUL byte' }
    $entries = [Collections.Generic.List[string]]::new()
    $names = [Collections.Generic.HashSet[string]]::new(
        [StringComparer]::OrdinalIgnoreCase)
    foreach ($line in [IO.File]::ReadAllLines($file.FullName, [Text.Encoding]::UTF8)) {
        $trimmed = $line.Trim()
        if ($trimmed.Length -eq 0 -or $trimmed.StartsWith('#')) { continue }
        if ($trimmed -notmatch '^([A-Za-z_][A-Za-z0-9_]*)=(.*)$') {
            throw 'environment file contract is invalid'
        }
        $name = $Matches[1]
        if ($ForbiddenNames -icontains $name -or -not $names.Add($name)) {
            throw 'environment file contains a forbidden or duplicate name'
        }
        $entries.Add($trimmed)
    }
    return ,$entries.ToArray()
}

function Test-Administrator {
    $principal = [Security.Principal.WindowsPrincipal]::new(
        [Security.Principal.WindowsIdentity]::GetCurrent())
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Invoke-Nssm([string[]]$Arguments) {
    & $script:Nssm @Arguments *> $null
    if ($LASTEXITCODE -ne 0) { throw 'Windows service manager command failed' }
}

function Set-ServiceEnvironment([string]$ServiceName, [string[]]$Entries) {
    $parameters = "HKLM:\SYSTEM\CurrentControlSet\Services\$ServiceName\Parameters"
    if (-not (Test-Path -LiteralPath $parameters -PathType Container)) {
        throw 'service parameters registry key is unavailable'
    }
    New-ItemProperty -LiteralPath $parameters -Name 'AppEnvironmentExtra' `
        -PropertyType MultiString -Value $Entries -Force | Out-Null
}

if (-not $IsWindows) { throw 'TasteGeo Windows services require Windows' }
if (-not [IO.Path]::IsPathFullyQualified($LogDirectory)) {
    throw 'log directory must be absolute'
}

$serverBinary = Get-RegularFile $ServerBinaryPath 'TasteGeo server binary'
if ($serverBinary.Extension -cne '.exe') { throw 'server binary is not a Windows executable' }
$magic = Get-Content -LiteralPath $serverBinary.FullName -AsByteStream -TotalCount 2
if ($magic.Count -ne 2 -or $magic[0] -ne 0x4d -or $magic[1] -ne 0x5a) {
    throw 'server binary is not a Windows PE file'
}
$serverConfig = Get-RegularFile $ServerConfigPath 'TasteGeo server configuration' 1MB
$config = Get-Content -LiteralPath $serverConfig.FullName -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 10
$expectedConfigNames = @('data_dir', 'listen_address', 'online_resource',
    'schema_version', 'state_path', 'tile_cache_dir', 'watch_data_dir') | Sort-Object
$actualConfigNames = @($config.PSObject.Properties.Name | Sort-Object)
if (($actualConfigNames -join ',') -cne ($expectedConfigNames -join ',') -or
    [int]$config.schema_version -ne 1) {
    throw 'TasteGeo server configuration contract is invalid'
}
foreach ($name in @('data_dir', 'state_path', 'tile_cache_dir')) {
    if (-not [IO.Path]::IsPathFullyQualified([string]$config.$name)) {
        throw 'TasteGeo server configuration path is not absolute'
    }
}

$adminRoot = [IO.Path]::GetFullPath($AdminStandaloneDirectory)
$adminServer = Get-RegularFile (Join-Path $adminRoot 'server.js') `
    'TasteGeo Admin standalone server' 4MB
$adminPackage = Get-RegularFile (Join-Path $adminRoot 'package.json') `
    'TasteGeo Admin standalone package metadata' 1MB
$adminMetadata = Get-Content -LiteralPath $adminPackage.FullName -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 10
if ([string]$adminMetadata.type -cne 'module' -or
    -not (Test-Path -LiteralPath (Join-Path $adminRoot 'dist') -PathType Container) -or
    -not (Test-Path -LiteralPath (Join-Path $adminRoot 'node_modules\vinext') -PathType Container)) {
    throw 'TasteGeo Admin standalone contract is invalid'
}

if ([string]::IsNullOrWhiteSpace($NodePath)) {
    $node = Get-Command node.exe -ErrorAction SilentlyContinue
    if (-not $node) { throw 'Node.js runtime is unavailable' }
    $NodePath = $node.Source
}
$nodeBinary = Get-RegularFile $NodePath 'Node.js runtime'
if ($nodeBinary.Extension -cne '.exe') { throw 'Node.js runtime is not a Windows executable' }

if ([string]::IsNullOrWhiteSpace($NssmPath)) {
    $nssmCommand = Get-Command nssm.exe -ErrorAction SilentlyContinue
    if (-not $nssmCommand) { throw 'NSSM is unavailable' }
    $NssmPath = $nssmCommand.Source
}
$script:Nssm = (Get-RegularFile $NssmPath 'NSSM executable').FullName

$serverEnvironment = @(Get-EnvironmentEntries $ServerEnvironmentPath `
        @('GEOSERVER_RS_CONFIG_FILE'))
$serverEnvironment += "GEOSERVER_RS_CONFIG_FILE=$($serverConfig.FullName)"
$null = Get-EnvironmentEntries $AdminEnvironmentPath @('PORT', 'HOST')
$adminEnvironment = @("PORT=$AdminPort", 'HOST=127.0.0.1')

$suffix = $Version -replace '[^A-Za-z0-9]', '_'
$serverServiceName = "tastegeo_server_$suffix"
$adminServiceName = "tastegeo_admin_$suffix"
foreach ($serviceName in @($serverServiceName, $adminServiceName)) {
    if (Get-Service -Name $serviceName -ErrorAction SilentlyContinue) {
        throw 'a versioned TasteGeo service already exists'
    }
}

Write-Output 'TASTEGEO_WINDOWS_PRODUCT_PREFLIGHT=PASS'
Write-Output "TASTEGEO_WINDOWS_PRODUCT_SERVER_SERVICE=$serverServiceName"
Write-Output "TASTEGEO_WINDOWS_PRODUCT_ADMIN_SERVICE=$adminServiceName"
Write-Output "TASTEGEO_WINDOWS_PRODUCT_APPLY=$([bool]$Apply)"
if (-not $Apply) { exit 0 }
if (-not (Test-Administrator)) { throw 'administrator token required for service installation' }

$installed = [Collections.Generic.List[string]]::new()
try {
    [IO.Directory]::CreateDirectory($LogDirectory) | Out-Null
    $serviceSid = if ($ServiceAccount -ceq 'NT AUTHORITY\LocalService') {
        '*S-1-5-19'
    } else {
        '*S-1-5-20'
    }
    & icacls.exe $LogDirectory /inheritance:e /grant:r `
        "${serviceSid}:(OI)(CI)M" *> $null
    if ($LASTEXITCODE -ne 0) { throw 'log directory ACL configuration failed' }

    Invoke-Nssm @('install', $serverServiceName, $serverBinary.FullName)
    $installed.Add($serverServiceName)
    Invoke-Nssm @('set', $serverServiceName, 'DisplayName', "TasteGeo Server $Version")
    Invoke-Nssm @('set', $serverServiceName, 'AppDirectory', $serverBinary.DirectoryName)
    Invoke-Nssm @('set', $serverServiceName, 'ObjectName', $ServiceAccount)
    Invoke-Nssm @('set', $serverServiceName, 'Start', 'SERVICE_AUTO_START')
    Invoke-Nssm @('set', $serverServiceName, 'AppExit', 'Default', 'Restart')
    Invoke-Nssm @('set', $serverServiceName, 'AppRestartDelay', '5000')
    Invoke-Nssm @('set', $serverServiceName, 'AppThrottle', '1500')
    Invoke-Nssm @('set', $serverServiceName, 'AppStopMethodConsole', '15000')
    Invoke-Nssm @('set', $serverServiceName, 'AppStdout',
        (Join-Path $LogDirectory 'server.stdout.log'))
    Invoke-Nssm @('set', $serverServiceName, 'AppStderr',
        (Join-Path $LogDirectory 'server.stderr.log'))
    Set-ServiceEnvironment $serverServiceName $serverEnvironment

    Invoke-Nssm @('install', $adminServiceName, $nodeBinary.FullName)
    $installed.Add($adminServiceName)
    $nodeArguments = '--env-file="{0}" "{1}"' -f `
        (Get-RegularFile $AdminEnvironmentPath 'TasteGeo Admin environment' 1MB).FullName,
        $adminServer.FullName
    Invoke-Nssm @('set', $adminServiceName, 'DisplayName', "TasteGeo Admin $Version")
    Invoke-Nssm @('set', $adminServiceName, 'AppDirectory', $adminRoot)
    Invoke-Nssm @('set', $adminServiceName, 'AppParameters', $nodeArguments)
    Invoke-Nssm @('set', $adminServiceName, 'ObjectName', $ServiceAccount)
    Invoke-Nssm @('set', $adminServiceName, 'Start', 'SERVICE_AUTO_START')
    Invoke-Nssm @('set', $adminServiceName, 'DependOnService', $serverServiceName)
    Invoke-Nssm @('set', $adminServiceName, 'AppExit', 'Default', 'Restart')
    Invoke-Nssm @('set', $adminServiceName, 'AppRestartDelay', '5000')
    Invoke-Nssm @('set', $adminServiceName, 'AppThrottle', '1500')
    Invoke-Nssm @('set', $adminServiceName, 'AppStopMethodConsole', '15000')
    Invoke-Nssm @('set', $adminServiceName, 'AppStdout',
        (Join-Path $LogDirectory 'admin.stdout.log'))
    Invoke-Nssm @('set', $adminServiceName, 'AppStderr',
        (Join-Path $LogDirectory 'admin.stderr.log'))
    Set-ServiceEnvironment $adminServiceName $adminEnvironment

    foreach ($serviceName in @($serverServiceName, $adminServiceName)) {
        if (-not (Get-Service -Name $serviceName -ErrorAction SilentlyContinue)) {
            throw 'TasteGeo service registration verification failed'
        }
    }
    Write-Output 'TASTEGEO_WINDOWS_PRODUCT_INSTALL=PASS'
} catch {
    for ($index = $installed.Count - 1; $index -ge 0; $index--) {
        & $script:Nssm remove $installed[$index] confirm *> $null
    }
    throw
}

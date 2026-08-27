param(
    [Parameter(Mandatory)]
    [ValidatePattern('^[A-Za-z][A-Za-z0-9_.-]{2,63}$')]
    [string]$ServiceName,
    [Parameter(Mandatory)]
    [string]$BinaryPath,
    [Parameter(Mandatory)]
    [string]$ConfigPath,
    [string]$NssmPath = '',
    [ValidateSet('NT AUTHORITY\LocalService', 'NT AUTHORITY\NetworkService')]
    [string]$ServiceAccount = 'NT AUTHORITY\LocalService',
    [switch]$Apply
)

$ErrorActionPreference = 'Stop'

function Get-RegularFile([string]$Path, [string]$Label) {
    if (-not [IO.Path]::IsPathFullyQualified($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "$Label is unavailable"
    }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0) {
        throw "$Label is invalid"
    }
    return $item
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

if (-not $IsWindows) { throw 'Windows native service installation requires Windows' }
$binary = Get-RegularFile $BinaryPath 'native binary'
$config = Get-RegularFile $ConfigPath 'native configuration'
if ($binary.Extension -cne '.exe') { throw 'native binary is not a Windows executable' }
$magic = Get-Content -LiteralPath $binary.FullName -AsByteStream -TotalCount 2
if ($magic.Count -ne 2 -or $magic[0] -ne 0x4d -or $magic[1] -ne 0x5a) {
    throw 'native binary is not a Windows PE file'
}
if ($config.Length -gt 1MB) { throw 'native configuration is oversized' }
$document = Get-Content -LiteralPath $config.FullName -Raw -Encoding UTF8 |
    ConvertFrom-Json -Depth 10
$expected = @('data_dir', 'listen_address', 'online_resource', 'schema_version',
    'state_path', 'tile_cache_dir', 'watch_data_dir') | Sort-Object
$actual = @($document.PSObject.Properties.Name | Sort-Object)
if (($actual -join ',') -cne ($expected -join ',') -or [int]$document.schema_version -ne 1) {
    throw 'native configuration contract is invalid'
}
foreach ($name in @('data_dir', 'tile_cache_dir', 'state_path')) {
    if (-not [IO.Path]::IsPathFullyQualified([string]$document.$name)) {
        throw 'native configuration path is not absolute'
    }
}
if (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue) {
    throw 'Windows service already exists'
}

if ([string]::IsNullOrWhiteSpace($NssmPath)) {
    $command = Get-Command nssm -ErrorAction SilentlyContinue
    if (-not $command) { throw 'NSSM is unavailable' }
    $NssmPath = $command.Source
}
$script:Nssm = (Get-RegularFile $NssmPath 'NSSM executable').FullName

Write-Output 'WINDOWS_NATIVE_SERVICE_INSTALL_PREFLIGHT=PASS'
Write-Output "WINDOWS_NATIVE_SERVICE_INSTALL_APPLY=$([bool]$Apply)"
if (-not $Apply) { exit 0 }
if (-not (Test-Administrator)) { throw 'administrator token required for service installation' }

$installed = $false
try {
    Invoke-Nssm @('install', $ServiceName, $binary.FullName)
    $installed = $true
    Invoke-Nssm @('set', $ServiceName, 'AppDirectory', $binary.DirectoryName)
    Invoke-Nssm @('set', $ServiceName, 'AppEnvironmentExtra',
        "GEOSERVER_RS_CONFIG_FILE=$($config.FullName)")
    Invoke-Nssm @('set', $ServiceName, 'ObjectName', $ServiceAccount)
    Invoke-Nssm @('set', $ServiceName, 'Start', 'SERVICE_AUTO_START')
    Invoke-Nssm @('set', $ServiceName, 'AppExit', 'Default', 'Restart')
    Invoke-Nssm @('set', $ServiceName, 'AppRestartDelay', '5000')
    Invoke-Nssm @('set', $ServiceName, 'AppThrottle', '1500')
    Invoke-Nssm @('set', $ServiceName, 'AppStopMethodConsole', '15000')
    if (-not (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue)) {
        throw 'Windows service was not registered'
    }
    Write-Output 'WINDOWS_NATIVE_SERVICE_INSTALL=PASS'
} catch {
    if ($installed) { & $script:Nssm remove $ServiceName confirm *> $null }
    throw
}

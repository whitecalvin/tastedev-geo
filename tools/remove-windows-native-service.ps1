param(
    [Parameter(Mandatory)]
    [ValidatePattern('^[A-Za-z][A-Za-z0-9_.-]{2,63}$')]
    [string]$ServiceName,
    [Parameter(Mandatory)]
    [string]$ExpectedBinaryPath,
    [string]$NssmPath = '',
    [switch]$Apply
)

$ErrorActionPreference = 'Stop'

function Test-Administrator {
    $principal = [Security.Principal.WindowsPrincipal]::new(
        [Security.Principal.WindowsIdentity]::GetCurrent())
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

if (-not $IsWindows) { throw 'Windows native service removal requires Windows' }
if (-not [IO.Path]::IsPathFullyQualified($ExpectedBinaryPath) -or
    -not (Test-Path -LiteralPath $ExpectedBinaryPath -PathType Leaf)) {
    throw 'expected native binary is unavailable'
}
$expectedBinary = (Resolve-Path -LiteralPath $ExpectedBinaryPath).Path
$service = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
if (-not $service) { throw 'Windows service is unavailable' }

if ([string]::IsNullOrWhiteSpace($NssmPath)) {
    $command = Get-Command nssm -ErrorAction SilentlyContinue
    if (-not $command) { throw 'NSSM is unavailable' }
    $NssmPath = $command.Source
}
$nssm = (Resolve-Path -LiteralPath $NssmPath).Path
$application = (& $nssm get $ServiceName Application 2>$null | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($application) -or
    -not [IO.Path]::IsPathFullyQualified($application) -or
    (Resolve-Path -LiteralPath $application).Path -cne $expectedBinary) {
    throw 'Windows service Application ownership does not match expected binary'
}
$registryPath = "HKLM:\SYSTEM\CurrentControlSet\Services\$ServiceName"
$imagePath = if (Test-Path -LiteralPath $registryPath) {
    [string](Get-ItemPropertyValue -LiteralPath $registryPath -Name ImagePath -ErrorAction Stop)
} else { '' }
if ([string]::IsNullOrWhiteSpace($imagePath)) { throw 'Windows service ImagePath is unavailable' }

Write-Output 'WINDOWS_NATIVE_SERVICE_REMOVE_PREFLIGHT=PASS'
Write-Output "WINDOWS_NATIVE_SERVICE_REMOVE_APPLY=$([bool]$Apply)"
if (-not $Apply) { exit 0 }
if (-not (Test-Administrator)) { throw 'administrator token required for service removal' }

if ($service.Status -ne [ServiceProcess.ServiceControllerStatus]::Stopped) {
    Stop-Service -Name $ServiceName -ErrorAction Stop
    $service.WaitForStatus([ServiceProcess.ServiceControllerStatus]::Stopped,
        [TimeSpan]::FromSeconds(30))
}
& $nssm remove $ServiceName confirm *> $null
if ($LASTEXITCODE -ne 0 -or (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue)) {
    throw 'Windows service remove failed'
}
Write-Output 'WINDOWS_NATIVE_SERVICE_REMOVE=PASS'

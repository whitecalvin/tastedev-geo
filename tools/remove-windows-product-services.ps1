param(
    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+(?:[-+][A-Za-z0-9.-]+)?$')]
    [string]$Version,
    [Parameter(Mandatory)]
    [string]$ExpectedServerBinaryPath,
    [Parameter(Mandatory)]
    [string]$ExpectedNodePath,
    [string]$NssmPath = '',
    [switch]$Apply
)

$ErrorActionPreference = 'Stop'

function Test-Administrator {
    $principal = [Security.Principal.WindowsPrincipal]::new(
        [Security.Principal.WindowsIdentity]::GetCurrent())
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

if (-not $IsWindows) { throw 'TasteGeo Windows services require Windows' }
foreach ($path in @($ExpectedServerBinaryPath, $ExpectedNodePath)) {
    if (-not [IO.Path]::IsPathFullyQualified($path) -or
        -not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'expected service application is unavailable'
    }
}
if ([string]::IsNullOrWhiteSpace($NssmPath)) {
    $command = Get-Command nssm.exe -ErrorAction SilentlyContinue
    if (-not $command) { throw 'NSSM is unavailable' }
    $NssmPath = $command.Source
}
if (-not (Test-Path -LiteralPath $NssmPath -PathType Leaf)) {
    throw 'NSSM executable is unavailable'
}

$suffix = $Version -replace '[^A-Za-z0-9]', '_'
$expected = [ordered]@{
    "tastegeo_admin_$suffix" = (Resolve-Path -LiteralPath $ExpectedNodePath).Path
    "tastegeo_server_$suffix" = (Resolve-Path -LiteralPath $ExpectedServerBinaryPath).Path
}
foreach ($entry in $expected.GetEnumerator()) {
    if (-not (Get-Service -Name $entry.Key -ErrorAction SilentlyContinue)) {
        throw 'versioned TasteGeo service is unavailable'
    }
    $application = (& $NssmPath get $entry.Key Application 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($application) -or
        -not [IO.Path]::IsPathFullyQualified($application) -or
        (Resolve-Path -LiteralPath $application).Path -cne $entry.Value) {
        throw 'TasteGeo service ownership does not match the expected application'
    }
}

Write-Output 'TASTEGEO_WINDOWS_PRODUCT_REMOVE_PREFLIGHT=PASS'
Write-Output "TASTEGEO_WINDOWS_PRODUCT_REMOVE_APPLY=$([bool]$Apply)"
if (-not $Apply) { exit 0 }
if (-not (Test-Administrator)) { throw 'administrator token required for service removal' }

foreach ($serviceName in $expected.Keys) {
    $service = Get-Service -Name $serviceName -ErrorAction Stop
    if ($service.Status -ne [ServiceProcess.ServiceControllerStatus]::Stopped) {
        Stop-Service -Name $serviceName -ErrorAction Stop
        $service.WaitForStatus([ServiceProcess.ServiceControllerStatus]::Stopped,
            [TimeSpan]::FromSeconds(30))
    }
    & $NssmPath remove $serviceName confirm *> $null
    if ($LASTEXITCODE -ne 0 -or
        (Get-Service -Name $serviceName -ErrorAction SilentlyContinue)) {
        throw 'TasteGeo service removal failed'
    }
}
Write-Output 'TASTEGEO_WINDOWS_PRODUCT_REMOVE=PASS'

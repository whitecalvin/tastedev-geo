param(
    [Parameter(Mandatory)]
    [ValidatePattern('^[A-Za-z][A-Za-z0-9_.-]{2,63}$')]
    [string]$ServiceName,
    [Parameter(Mandatory)]
    [string]$BinaryPath,
    [Parameter(Mandatory)]
    [string]$ConfigPath,
    [Parameter(Mandatory)]
    [string]$OutputDirectory,
    [string]$NssmPath = '',
    [ValidateRange(10, 180)]
    [int]$TimeoutSeconds = 90,
    [switch]$Apply
)

$ErrorActionPreference = 'Stop'
$rust = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))

function Test-Administrator {
    $principal = [Security.Principal.WindowsPrincipal]::new(
        [Security.Principal.WindowsIdentity]::GetCurrent())
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Get-RegularFile([string]$Path, [uint64]$Maximum, [string]$Label) {
    if (-not [IO.Path]::IsPathFullyQualified($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "$Label is unavailable" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or [uint64]$item.Length -gt $Maximum) {
        throw "$Label is invalid"
    }
    return $item
}

function Get-ServiceRecord {
    $record = Get-CimInstance Win32_Service -Filter "Name='$ServiceName'" -ErrorAction Stop
    if ($record.StartName -notin @('NT AUTHORITY\LocalService', 'NT AUTHORITY\NetworkService')) {
        throw 'service identity is not an approved non-administrator account'
    }
    return $record
}

function Wait-ServiceState([string]$State) {
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    do {
        $service = Get-Service -Name $ServiceName -ErrorAction Stop
        if ([string]$service.Status -eq $State) { return }
        Start-Sleep -Milliseconds 250
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'service state transition timed out'
}

function Wait-Ready([int]$Port) {
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    do {
        try {
            $response = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/health/ready" `
                -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -eq 200) { return }
        } catch { }
        Start-Sleep -Milliseconds 250
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'service readiness timed out'
}

function Wait-NewProcess([uint32]$Previous) {
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    do {
        $record = Get-ServiceRecord
        if ($record.State -eq 'Running' -and [uint32]$record.ProcessId -ne 0 -and
            [uint32]$record.ProcessId -ne $Previous) {
            return [uint32]$record.ProcessId
        }
        Start-Sleep -Milliseconds 250
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'service recovery did not create a new process'
}

if (-not $IsWindows) { throw 'Windows native service qualification requires Windows' }
$binary = Get-RegularFile $BinaryPath 1GB 'candidate binary'
$config = Get-RegularFile $ConfigPath 1MB 'native configuration'
$document = Get-Content -LiteralPath $config.FullName -Raw -Encoding UTF8 | ConvertFrom-Json -Depth 10
if ([int]$document.schema_version -ne 1 -or
    [string]$document.listen_address -notmatch '^127\.0\.0\.1:([0-9]{1,5})$') {
    throw 'qualification requires a numeric loopback listener'
}
$port = [int]$Matches[1]
if ($port -lt 1024 -or $port -gt 65535 -or
    [string]$document.online_resource -notmatch "^http://127\.0\.0\.1:$port(?:/|$)") {
    throw 'qualification listener contract is invalid'
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$target = [IO.Path]::GetFullPath((Join-Path $rust 'target')).TrimEnd('\', '/')
if (-not $output.StartsWith($target + [IO.Path]::DirectorySeparatorChar,
        [StringComparison]::OrdinalIgnoreCase) -or (Test-Path -LiteralPath $output)) {
    throw 'qualification output must be a new directory below target'
}
if (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue) {
    throw 'qualification service already exists'
}

Write-Output 'WINDOWS_NATIVE_SERVICE_QUALIFICATION_PREFLIGHT=PASS'
Write-Output "WINDOWS_NATIVE_SERVICE_QUALIFICATION_APPLY=$([bool]$Apply)"
if (-not $Apply) { exit 0 }
if (-not (Test-Administrator)) { throw 'administrator token required for service qualification' }

$staging = "$output.staging-$PID-$([guid]::NewGuid().ToString('N'))"
$installed = $false
$firstProcessId = [uint32]0
$secondProcessId = [uint32]0
try {
    [IO.Directory]::CreateDirectory($staging) | Out-Null
    $installArguments = @{
        ServiceName = $ServiceName
        BinaryPath = $binary.FullName
        ConfigPath = $config.FullName
        Apply = $true
    }
    if (-not [string]::IsNullOrWhiteSpace($NssmPath)) { $installArguments.NssmPath = $NssmPath }
    & (Join-Path $PSScriptRoot 'install-windows-native-service.ps1') @installArguments
    if ($LASTEXITCODE -ne 0) { throw 'service installation failed' }
    $installed = $true

    Start-Service -Name $ServiceName -ErrorAction Stop
    Wait-ServiceState 'Running'
    Wait-Ready $port
    $first = Get-ServiceRecord
    $firstProcessId = [uint32]$first.ProcessId
    if ($firstProcessId -eq 0) { throw 'service process identity is unavailable' }

    $recoveryWatch = [Diagnostics.Stopwatch]::StartNew()
    Stop-Process -Id $firstProcessId -Force -ErrorAction Stop
    $secondProcessId = Wait-NewProcess $firstProcessId
    Wait-Ready $port
    $recoveryWatch.Stop()

    $stopWatch = [Diagnostics.Stopwatch]::StartNew()
    Stop-Service -Name $ServiceName -ErrorAction Stop
    Wait-ServiceState 'Stopped'
    $stopWatch.Stop()
    $removeArguments = @{
        ServiceName = $ServiceName
        ExpectedBinaryPath = $binary.FullName
        Apply = $true
    }
    if (-not [string]::IsNullOrWhiteSpace($NssmPath)) { $removeArguments.NssmPath = $NssmPath }
    & (Join-Path $PSScriptRoot 'remove-windows-native-service.ps1') @removeArguments
    if ($LASTEXITCODE -ne 0) { throw 'service removal failed' }
    $installed = $false

    $evidence = [ordered]@{
        schema_version = 1
        profile = 'windows-native-service-rehearsal'
        decision = 'pass'
        release_evidence = $false
        source_commit = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
        candidate_binary_sha256 = (Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        config_sha256 = (Get-FileHash -LiteralPath $config.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        non_administrator_service_identity = $true
        initial_readiness = $true
        forced_process_failure_observed = $true
        replacement_process_observed = ($secondProcessId -ne $firstProcessId)
        recovery_readiness = $true
        recovery_milliseconds = [uint64]$recoveryWatch.ElapsedMilliseconds
        service_stop_observed = $true
        service_stop_milliseconds = [uint64]$stopWatch.ElapsedMilliseconds
        service_removed = $true
        acl_write_denial_observed = $false
        application_graceful_exit_code_observed = $false
    }
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes(
        (($evidence | ConvertTo-Json -Depth 10) + "`n"))
    $stream = [IO.File]::Open((Join-Path $staging 'summary.json'), [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
    finally { $stream.Dispose(); [Array]::Clear($bytes, 0, $bytes.Length) }
    Move-Item -LiteralPath $staging -Destination $output
    Write-Output 'WINDOWS_NATIVE_SERVICE_QUALIFICATION=PASS'
    Write-Output 'WINDOWS_NATIVE_SERVICE_QUALIFICATION_RELEASE_EVIDENCE=false'
} finally {
    if ($installed -and (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue)) {
        try {
            $removeArguments = @{
                ServiceName = $ServiceName
                ExpectedBinaryPath = $binary.FullName
                Apply = $true
            }
            if (-not [string]::IsNullOrWhiteSpace($NssmPath)) {
                $removeArguments.NssmPath = $NssmPath
            }
            & (Join-Path $PSScriptRoot 'remove-windows-native-service.ps1') @removeArguments *> $null
        } catch { }
    }
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
}

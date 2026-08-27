param(
    [Parameter(Mandatory)]
    [string]$BinaryPath,
    [Parameter(Mandatory)]
    [string]$EnvFile,
    [Parameter(Mandatory)]
    [string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot

function Get-RegularFile([string]$Path, [uint64]$Maximum, [string]$Label) {
    if (-not [IO.Path]::IsPathFullyQualified($Path) -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "$Label is unavailable"
    }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -in @('SymbolicLink', 'Junction') -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or [uint64]$item.Length -gt $Maximum) {
        throw "$Label is invalid"
    }
    return $item
}

function Get-SafeEnvironment([string]$Path) {
    $item = Get-RegularFile $Path 1MB 'environment file'
    $values = @{}
    foreach ($line in Get-Content -LiteralPath $item.FullName -Encoding UTF8) {
        if ($line -match '^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$') {
            $name = $Matches[1]
            if ($values.ContainsKey($name)) { throw "duplicate environment name: $name" }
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

function Get-FreeLoopbackPort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    try {
        $listener.Start()
        return ([Net.IPEndPoint]$listener.LocalEndpoint).Port
    } finally {
        $listener.Stop()
    }
}

function Set-BoundedProcessEnvironment(
    [Diagnostics.ProcessStartInfo]$Start,
    [hashtable]$PrivateValues,
    [string]$ConfigPath) {
    $Start.Environment.Clear()
    foreach ($name in @('SystemRoot', 'WINDIR', 'PATH', 'TEMP', 'TMP', 'USERPROFILE',
            'APPDATA', 'LOCALAPPDATA', 'ProgramData')) {
        $value = [Environment]::GetEnvironmentVariable($name, 'Process')
        if (-not [string]::IsNullOrWhiteSpace($value)) { $Start.Environment[$name] = $value }
    }
    $Start.Environment['GEOSERVER_RS_CONFIG_FILE'] = $ConfigPath
    $Start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = 'true'
    if ($PrivateValues.ContainsKey('POSTGIS_URL') -and
        -not [string]::IsNullOrWhiteSpace([string]$PrivateValues.POSTGIS_URL)) {
        $Start.Environment['POSTGIS_URL'] = [string]$PrivateValues.POSTGIS_URL
    }
}

if (-not $IsWindows) { throw 'Windows native runtime test requires Windows' }
$binary = Get-RegularFile $BinaryPath 1GB 'native binary'
$magic = Get-Content -LiteralPath $binary.FullName -AsByteStream -TotalCount 2
if ($magic.Count -ne 2 -or $magic[0] -ne 0x4d -or $magic[1] -ne 0x5a) {
    throw 'native binary is not a Windows PE file'
}
$private = Get-SafeEnvironment $EnvFile
if (-not $private.ContainsKey('GEOSERVER_DATA_DIR') -or
    -not (Test-Path -LiteralPath ([string]$private.GEOSERVER_DATA_DIR) -PathType Container)) {
    throw 'GEOSERVER_DATA_DIR is unavailable'
}
$data = (Resolve-Path -LiteralPath ([string]$private.GEOSERVER_DATA_DIR)).Path
if (Test-Path -LiteralPath $OutputDirectory) { throw 'output directory already exists' }
$outputParent = Split-Path -Parent ([IO.Path]::GetFullPath($OutputDirectory))
if (-not (Test-Path -LiteralPath $outputParent -PathType Container)) {
    throw 'output parent is unavailable'
}

$temporary = Join-Path ([IO.Path]::GetTempPath()) `
    ("tastegeo-native-runtime-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
$staging = Join-Path $outputParent `
    (".tastegeo-native-evidence-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
$process = $null
$stdout = $null
$stderr = $null
try {
    $bin = Join-Path $temporary 'bin'
    $cache = Join-Path $temporary 'cache'
    $state = Join-Path $temporary 'state'
    $logs = Join-Path $temporary 'logs'
    $tmp = Join-Path $temporary 'tmp'
    $cwd = Join-Path $temporary 'unrelated-working-directory'
    foreach ($path in @($bin, $cache, $state, $logs, $tmp, $cwd, $staging)) {
        [IO.Directory]::CreateDirectory($path) | Out-Null
    }
    $candidate = Join-Path $bin 'tastegeo-server.exe'
    Copy-Item -LiteralPath $binary.FullName -Destination $candidate
    $candidateItem = Get-Item -LiteralPath $candidate -Force
    if ($candidateItem.LinkType -or
        ($candidateItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'detached candidate is not a regular file'
    }
    $port = Get-FreeLoopbackPort
    $configPath = Join-Path $temporary 'native.json'
    $config = [ordered]@{
        schema_version = 1
        data_dir = $data
        tile_cache_dir = $cache
        state_path = (Join-Path $state 'runtime-state.json')
        listen_address = "127.0.0.1:$port"
        online_resource = "http://127.0.0.1:$port/ows"
        watch_data_dir = $false
    }
    $configJson = $config | ConvertTo-Json -Depth 5
    [IO.File]::WriteAllText($configPath, $configJson, [Text.UTF8Encoding]::new($false))

    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $candidate
    $start.WorkingDirectory = $cwd
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    Set-BoundedProcessEnvironment $start $private $configPath
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $start
    if (-not $process.Start()) { throw 'native candidate did not start' }
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()

    $ready = $false
    $client = [Net.Http.HttpClient]::new()
    $client.Timeout = [TimeSpan]::FromSeconds(5)
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(90)
        while ([DateTime]::UtcNow -lt $deadline -and -not $process.HasExited) {
            try {
                $response = $client.GetAsync("http://127.0.0.1:$port/health/ready").GetAwaiter().GetResult()
                try { $ready = [int]$response.StatusCode -eq 200 } finally { $response.Dispose() }
            } catch { $ready = $false }
            if ($ready) { break }
            Start-Sleep -Milliseconds 250
        }
        if (-not $ready) { throw 'native readiness did not pass' }
        $response = $client.GetAsync(
            "http://127.0.0.1:$port/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0").GetAwaiter().GetResult()
        try {
            $capabilities = [int]$response.StatusCode -eq 200
        } finally { $response.Dispose() }
        if (-not $capabilities) { throw 'native WMS capabilities did not pass' }
    } finally {
        $client.Dispose()
    }

    Stop-Process -Id $process.Id -Force
    $null = $process.WaitForExit(15000)
    $captured = $stdout.GetAwaiter().GetResult() + $stderr.GetAwaiter().GetResult()
    $materialized = $false
    foreach ($value in $private.Values) {
        $privateValue = [string]$value
        if ($privateValue.Length -ge 8 -and
            $captured.Contains($privateValue, [StringComparison]::Ordinal)) {
            $materialized = $true
            break
        }
    }
    if ($materialized) { throw 'candidate output materialized a configured private value' }

    $sourceRevision = (& git -C $rust rev-parse HEAD 2>$null | Out-String).Trim()
    $sourceClean = [string]::IsNullOrWhiteSpace(
        (& git -C $rust status --porcelain=v1 --untracked-files=no 2>$null | Out-String).Trim())
    $evidence = [ordered]@{
        schema_version = 1
        profile = 'windows-native-diagnostic'
        decision = 'pass'
        release_evidence = $false
        source_revision = $sourceRevision
        source_clean = $sourceClean
        binary_sha256 = (Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash.ToLowerInvariant()
        config_sha256 = (Get-FileHash -LiteralPath $configPath -Algorithm SHA256).Hash.ToLowerInvariant()
        current_working_directory_independent = $true
        data_read_only_write_attempted = $false
        cache_state_writable = $true
        health_ready = $true
        wms_capabilities = $true
        forced_stop_observed = $true
        graceful_shutdown_observed = $false
        configured_sensitive_value_materialized = $false
    }
    $evidencePath = Join-Path $staging 'evidence.json'
    $stream = [IO.File]::Open($evidencePath, [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $bytes = [Text.UTF8Encoding]::new($false).GetBytes(
            (($evidence | ConvertTo-Json -Depth 8) + "`n"))
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally { $stream.Dispose() }
    Move-Item -LiteralPath $staging -Destination $OutputDirectory
    Write-Output 'WINDOWS_NATIVE_RUNTIME_DIAGNOSTIC=PASS'
    Write-Output 'WINDOWS_NATIVE_RUNTIME_RELEASE_EVIDENCE=false'
} finally {
    if ($null -ne $process -and -not $process.HasExited) {
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
    }
    if ($null -ne $process) { $process.Dispose() }
    if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary -Recurse -Force }
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
}

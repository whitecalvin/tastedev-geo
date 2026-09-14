param(
    [ValidateRange(1024, 65535)][int]$Port = 18093,
    [ValidateRange(5, 120)][int]$RecoveryTimeoutSeconds = 45,
    [string]$EnvFile = (Join-Path $PSScriptRoot '..\.env')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'owned-candidate-environment.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rust = $root
$evidence = Join-Path $root 'target\fault-recovery\process-restart'

function Get-Setting([string]$Name) {
    $current = [Environment]::GetEnvironmentVariable($Name, 'Process')
    if (-not [string]::IsNullOrWhiteSpace($current)) { return $current }
    foreach ($line in Get-Content -LiteralPath $EnvFile -Encoding UTF8) {
        if ($line -match ('^\s*(?:export\s+)?' + [Regex]::Escape($Name) + '\s*=\s*(.*)$')) {
            $value = $Matches[1].Trim()
            if ($value.Length -ge 2 -and (($value[0] -eq '"' -and $value[-1] -eq '"') -or ($value[0] -eq "'" -and $value[-1] -eq "'"))) {
                return $value.Substring(1, $value.Length - 2)
            }
            return $value
        }
    }
    return $null
}

foreach ($name in 'GEOSERVER_DATA_DIR','POSTGIS_URL') {
    $value = Get-Setting $name
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$name is missing" }
    [Environment]::SetEnvironmentVariable($name, $value, 'Process')
}

& cargo build --manifest-path (Join-Path $rust 'Cargo.toml') -p tastegeo-server --quiet
if ($LASTEXITCODE -ne 0) { throw 'restart recovery build failed' }

$candidateBase = "http://127.0.0.1:$Port"
$readerCredential = [Guid]::NewGuid().ToString('N') + [Guid]::NewGuid().ToString('N')
$start = [Diagnostics.ProcessStartInfo]::new()
Reset-OwnedCandidateEnvironment $start
$start.FileName = Join-Path $rust 'target\debug\tastegeo-server.exe'
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$Port"
$start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$candidateBase/ows"
$start.Environment['GEOSERVER_RS_BEARER_TOKEN'] = $readerCredential

function Start-OwnedCandidate {
    $candidateProcess = [Diagnostics.Process]::new()
    $candidateProcess.StartInfo = $start
    if (-not $candidateProcess.Start()) { throw 'candidate process start failed' }
    return $candidateProcess
}

function Wait-CandidateReady([Diagnostics.Process]$CandidateProcess) {
    $deadline = [DateTime]::UtcNow.AddSeconds($RecoveryTimeoutSeconds)
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($CandidateProcess.HasExited) { throw 'candidate exited before readiness' }
        try {
            $response = Invoke-WebRequest -Uri "$candidateBase/health/ready" -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$response.StatusCode -eq 200) { return }
        } catch { }
        Start-Sleep -Milliseconds 100
    }
    throw 'candidate readiness timeout'
}

$firstProcess = $null
$secondProcess = $null
try {
    $firstProcess = Start-OwnedCandidate
    Wait-CandidateReady $firstProcess
    $readerHeaders = @{ Authorization = "Bearer $readerCredential" }
    $capabilitiesUri = "$candidateBase/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0"
    $before = Invoke-WebRequest -Uri $capabilitiesUri -Headers $readerHeaders -TimeoutSec 10 -SkipHttpErrorCheck
    if ([int]$before.StatusCode -ne 200) { throw 'pre-restart integrity request failed' }
    $beforeBody = [string]$before.Content

    $recoveryWatch = [Diagnostics.Stopwatch]::StartNew()
    Stop-Process -Id $firstProcess.Id -Force
    $firstProcess.WaitForExit()
    $secondProcess = Start-OwnedCandidate
    Wait-CandidateReady $secondProcess
    $recoveryWatch.Stop()
    if ($recoveryWatch.ElapsedTicks -le 0) { throw 'restart recovery duration was not observable' }
    [uint64]$recoveryMicroseconds = [Math]::Ceiling([double]$recoveryWatch.ElapsedTicks * 1000000.0 / [Diagnostics.Stopwatch]::Frequency)

    $after = Invoke-WebRequest -Uri $capabilitiesUri -Headers $readerHeaders -TimeoutSec 10 -SkipHttpErrorCheck
    if ([int]$after.StatusCode -ne 200) { throw 'post-restart integrity request failed' }
    $integrityPreserved = [string]::Equals($beforeBody, [string]$after.Content, [StringComparison]::Ordinal)
    if (-not $integrityPreserved) { throw 'restart changed the public capabilities document' }

    New-Item -ItemType Directory -Path $evidence -Force | Out-Null
    [ordered]@{
        schema_version = 1
        release_evidence = $false
        scenario = 'candidate-process-forced-restart'
        recovery_microseconds = $recoveryMicroseconds
        process_exit_observed = $firstProcess.HasExited
        readiness_restored = $true
        integrity_preserved = $integrityPreserved
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $evidence 'summary.json') -Encoding utf8
    Write-Output 'PROCESS_RESTART_RECOVERY_GATE=PASS'
    Write-Output 'PROCESS_RESTART_SCENARIO_COUNT=1'
} finally {
    $readerCredential = $null
    $beforeBody = $null
    if ($null -ne $firstProcess -and -not $firstProcess.HasExited) { Stop-Process -Id $firstProcess.Id -Force }
    if ($null -ne $secondProcess -and -not $secondProcess.HasExited) { Stop-Process -Id $secondProcess.Id -Force }
}
